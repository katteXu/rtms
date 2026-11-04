//! BodyParts3D surfaces, embedded so a built executable needs no model downloads.
use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};
use serde::Deserialize;

#[derive(Deserialize)]
struct Part {
    id: String,
    name: String,
    kind: String,
    group: String,
    offset: usize,
    vertices: usize,
    indices: usize,
}
#[derive(Component)]
pub struct AnatomyPart {
    pub kind: String,
    pub left: bool,
}
#[derive(Resource, Default)]
pub struct ScalpSurface(pub Vec<[Vec3; 3]>);
impl ScalpSurface {
    /// Ray from the anatomical head centre to the actual triangulated scalp.
    pub fn contact(&self, requested: Vec3) -> Option<(Vec3, Vec3)> {
        let origin = Vec3::new(0., -0.2, 0.);
        let direction = (requested - origin).try_normalize()?;
        let mut nearest = f32::INFINITY;
        let mut contact = None;
        for [a, b, c] in &self.0 {
            let e1 = *b - *a;
            let e2 = *c - *a;
            let h = direction.cross(e2);
            let det = e1.dot(h);
            if det.abs() < 1e-7 {
                continue;
            }
            let s = origin - *a;
            let u = s.dot(h) / det;
            if !(0.0..=1.0).contains(&u) {
                continue;
            }
            let q = s.cross(e1);
            let v = direction.dot(q) / det;
            if v < 0. || u + v > 1. {
                continue;
            }
            let distance = e2.dot(q) / det;
            if distance > 0. && distance < nearest {
                nearest = distance;
                let mut normal = e1.cross(e2).normalize_or_zero();
                if normal.dot(direction) < 0. {
                    normal = -normal;
                }
                contact = Some((origin + direction * distance, normal));
            }
        }
        contact
    }
}
#[derive(Component)]
pub struct CortexMaterial {
    natural: Handle<StandardMaterial>,
    atlas: Handle<StandardMaterial>,
}
#[derive(Resource)]
pub struct AnatomyView {
    pub skin: u8,
    pub skull: bool,
    pub atlas: bool,
    pub left_open: bool,
    pub brain_only: bool,
    pub count: usize,
    pub triangles: usize,
    skin_material: Handle<StandardMaterial>,
}
impl Default for AnatomyView {
    fn default() -> Self {
        Self {
            skin: 1,
            skull: false,
            atlas: false,
            left_open: false,
            brain_only: false,
            count: 0,
            triangles: 0,
            skin_material: default(),
        }
    }
}
fn region_color(region: &str) -> Color {
    match region {
        "frontal" => Color::srgb(0.90, 0.68, 0.61),
        "parietal" => Color::srgb(0.88, 0.81, 0.58),
        "temporal" => Color::srgb(0.57, 0.79, 0.78),
        "occipital" => Color::srgb(0.72, 0.72, 0.88),
        "limbic" => Color::srgb(0.86, 0.67, 0.78),
        "cerebellum" => Color::srgb(0.80, 0.65, 0.56),
        "brainstem" => Color::srgb(0.86, 0.78, 0.59),
        _ => Color::srgb(0.74, 0.81, 0.70),
    }
}
pub fn spawn_anatomy(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    view: &mut AnatomyView,
) {
    let parts: Vec<Part> = serde_json::from_str(include_str!("../assets/anatomy/anatomy.json"))
        .expect("anatomical mesh manifest");
    let bytes = include_bytes!("../assets/anatomy/anatomy.bin");
    let natural = materials.add(StandardMaterial {
        base_color: Color::srgb(0.88, 0.72, 0.69),
        perceptual_roughness: 0.82,
        reflectance: 0.25,
        ..default()
    });
    // One uniform blue shell for scalp and face; no skin shading or eye detail.
    let scalp = materials.add(StandardMaterial {
        base_color: Color::srgba(0.48, 0.75, 0.91, 0.18),
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 1.0,
        reflectance: 0.0,
        unlit: true,
        ..default()
    });
    let bone = materials.add(StandardMaterial {
        base_color: Color::srgb(0.78, 0.73, 0.60),
        perceptual_roughness: 0.85,
        ..default()
    });
    view.skin_material = scalp.clone();
    view.count = parts.len();
    let mut surface = ScalpSurface::default();
    for part in parts {
        let mut positions = Vec::with_capacity(part.vertices);
        let mut normals = Vec::with_capacity(part.vertices);
        for i in 0..part.vertices {
            let at = part.offset + i * 24;
            let f = |j: usize| {
                f32::from_le_bytes(bytes[at + j * 4..at + j * 4 + 4].try_into().unwrap())
            };
            positions.push([f(0), f(1), f(2)]);
            normals.push([f(3), f(4), f(5)]);
        }
        let offset = part.offset + part.vertices * 24;
        let indices = (0..part.indices)
            .map(|i| {
                u32::from_le_bytes(
                    bytes[offset + i * 4..offset + i * 4 + 4]
                        .try_into()
                        .unwrap(),
                )
            })
            .collect::<Vec<_>>();
        view.triangles += indices.len() / 3;
        if part.kind == "head" || part.kind == "face" {
            surface.0.extend(indices.chunks_exact(3).map(|i| {
                [
                    Vec3::from_array(positions[i[0] as usize]),
                    Vec3::from_array(positions[i[1] as usize]),
                    Vec3::from_array(positions[i[2] as usize]),
                ]
            }));
        }
        let mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_indices(Indices::U32(indices));
        let color = materials.add(StandardMaterial {
            base_color: region_color(&part.group),
            perceptual_roughness: 0.82,
            reflectance: 0.25,
            ..default()
        });
        let mat = match part.kind.as_str() {
            "head" | "face" | "eye" => scalp.clone(),
            "skull" => bone.clone(),
            _ => natural.clone(),
        };
        let mut entity = commands.spawn((
            Name::new(format!("{} / {}", part.id, part.name)),
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(mat),
            Transform::default(),
            AnatomyPart {
                kind: part.kind.clone(),
                left: part.name.starts_with("Left") || part.name.contains("left"),
            },
        ));
        if part.kind == "brain" {
            entity.insert(CortexMaterial {
                natural: natural.clone(),
                atlas: color,
            });
        }
    }
    commands.insert_resource(surface);
}
pub fn update_anatomy(
    view: Res<AnatomyView>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut parts: Query<(
        &AnatomyPart,
        &mut Visibility,
        &mut MeshMaterial3d<StandardMaterial>,
        Option<&CortexMaterial>,
    )>,
) {
    if let Some(mat) = materials.get_mut(&view.skin_material) {
        mat.base_color = Color::srgba(0.48, 0.75, 0.91, if view.skin == 0 { 0.30 } else { 0.18 });
        mat.alpha_mode = AlphaMode::Blend;
    }
    for (part, mut visibility, mut material, cortex) in &mut parts {
        let visible = match part.kind.as_str() {
            "head" | "face" => view.skin != 2 && !view.brain_only,
            "eye" => false,
            "skull" => view.skull && !view.brain_only,
            _ => !(view.left_open && part.left),
        };
        *visibility = if visible {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
        if let Some(cortex) = cortex {
            material.0 = if view.atlas {
                cortex.atlas.clone()
            } else {
                cortex.natural.clone()
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coil_contact_uses_nearest_surface_and_outward_normal() {
        let triangle = |z| {
            [
                Vec3::new(-2., -2., z),
                Vec3::new(0., 2., z),
                Vec3::new(2., -2., z),
            ]
        };
        let scalp = ScalpSurface(vec![triangle(2.), triangle(1.)]);
        let (position, normal) = scalp.contact(Vec3::new(0., -0.2, 3.)).unwrap();
        assert!(position.abs_diff_eq(Vec3::new(0., -0.2, 1.), 1e-5));
        assert!(normal.abs_diff_eq(Vec3::Z, 1e-5));
    }

    #[test]
    fn coil_contact_rejects_empty_and_zero_direction_rays() {
        assert!(ScalpSurface::default().contact(Vec3::Z).is_none());
        assert!(
            ScalpSurface::default()
                .contact(Vec3::new(0., -0.2, 0.))
                .is_none()
        );
    }
}
