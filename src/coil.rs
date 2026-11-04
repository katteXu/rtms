//! Molded figure-eight treatment paddle and an insulated cable.
use crate::Coil;
use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};
use std::f32::consts::{PI, TAU};

/// Rounded closed casing, in local XZ, with the contact side facing -Y.
fn casing(radius: f32, thickness: f32) -> Mesh {
    let profile = [
        (0., -0.5),
        (0.86, -0.5),
        (0.96, -0.38),
        (1., -0.12),
        (1., 0.18),
        (0.96, 0.40),
        (0.86, 0.5),
        (0., 0.5),
    ];
    let segments = 96;
    let mut positions = Vec::new();
    let mut indices = Vec::new();
    for (r, y) in profile {
        for i in 0..=segments {
            let a = i as f32 / segments as f32 * TAU;
            positions.push([radius * r * a.cos(), y * thickness, radius * r * a.sin()]);
        }
    }
    for row in 0..profile.len() - 1 {
        for col in 0..segments {
            let a = (row * (segments + 1) + col) as u32;
            let b = a + (segments + 1) as u32;
            indices.extend_from_slice(&[a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_indices(Indices::U32(indices))
    .with_computed_normals()
}
fn cable_mesh() -> Mesh {
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut indices = Vec::new();
    let path = |t: f32| {
        Vec3::new(
            0.18 * t * t,
            0.025 + 0.16 * t - 0.85 * t * t,
            -1.18 - 1.30 * t,
        )
    };
    for row in 0..=64 {
        let t = row as f32 / 64.;
        let center = path(t);
        let tangent = Vec3::new(0.36 * t, 0.16 - 1.7 * t, -1.3).normalize();
        let right = tangent.cross(Vec3::X).normalize();
        let up = tangent.cross(right).normalize();
        for col in 0..=16 {
            let a = col as f32 / 16. * TAU;
            let n = right * a.cos() + up * a.sin();
            positions.push((center + n * 0.041).to_array());
            normals.push(n.to_array());
        }
    }
    for row in 0..64 {
        for col in 0..16 {
            let a = (row * 17 + col) as u32;
            let b = a + 17;
            indices.extend_from_slice(&[a, a + 1, b, a + 1, b + 1, b]);
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_indices(Indices::U32(indices))
}
pub fn spawn_coil(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    let shell = materials.add(StandardMaterial {
        base_color: Color::srgb(0.91, 0.94, 0.94),
        perceptual_roughness: 0.32,
        reflectance: 0.38,
        ..default()
    });
    let rubber = materials.add(StandardMaterial {
        base_color: Color::srgb(0.25, 0.32, 0.35),
        perceptual_roughness: 0.82,
        ..default()
    });
    let seam = materials.add(StandardMaterial {
        base_color: Color::srgb(0.52, 0.62, 0.64),
        perceptual_roughness: 0.6,
        ..default()
    });
    let accent = materials.add(StandardMaterial {
        base_color: Color::srgb(0.45, 0.76, 0.76),
        perceptual_roughness: 0.35,
        ..default()
    });
    let silver = materials.add(StandardMaterial {
        base_color: Color::srgb(0.67, 0.72, 0.74),
        metallic: 0.8,
        perceptual_roughness: 0.3,
        ..default()
    });
    let led = materials.add(StandardMaterial {
        base_color: Color::srgb(0.52, 0.88, 0.78),
        emissive: LinearRgba::new(0.08, 0.3, 0.22, 1.),
        ..default()
    });
    let lobe = meshes.add(casing(0.315, 0.125));
    let pad = meshes.add(casing(0.299, 0.033));
    let rim = meshes.add(Torus::new(0.307, 0.312));
    let trim = meshes.add(Torus::new(0.251, 0.255));
    let grip = meshes.add(Capsule3d::new(0.105, 0.68));
    let bridge = meshes.add(Capsule3d::new(0.12, 0.38));
    let stud = meshes.add(Sphere::new(0.014).mesh().uv(12, 8));
    let cable = meshes.add(cable_mesh());
    let sleeve = meshes.add(Cylinder::new(0.065, 0.18));
    let rib = meshes.add(Torus::new(0.058, 0.067));
    let light = meshes.add(Cuboid::new(0.045, 0.008, 0.12));
    commands
        .spawn((
            Name::new("Figure-eight TMS treatment paddle"),
            Transform::default(),
            Visibility::default(),
            Coil,
        ))
        .with_children(|parent| {
            for x in [-0.275, 0.275] {
                parent.spawn((
                    Mesh3d(lobe.clone()),
                    MeshMaterial3d(shell.clone()),
                    Transform::from_xyz(x, 0., 0.),
                ));
                parent.spawn((
                    Mesh3d(pad.clone()),
                    MeshMaterial3d(rubber.clone()),
                    Transform::from_xyz(x, -0.074, 0.),
                ));
                parent.spawn((
                    Mesh3d(rim.clone()),
                    MeshMaterial3d(seam.clone()),
                    Transform::from_xyz(x, -0.012, 0.),
                ));
                parent.spawn((
                    Mesh3d(trim.clone()),
                    MeshMaterial3d(accent.clone()),
                    Transform::from_xyz(x, 0.063, 0.),
                ));
                for z in [-0.21, 0.21] {
                    parent.spawn((
                        Mesh3d(stud.clone()),
                        MeshMaterial3d(silver.clone()),
                        Transform::from_xyz(x, 0.064, z).with_scale(Vec3::new(1., 0.32, 1.)),
                    ));
                }
            }
            parent.spawn((
                Mesh3d(bridge),
                MeshMaterial3d(shell.clone()),
                Transform::from_xyz(0., 0., -0.18).with_rotation(Quat::from_rotation_x(PI / 2.)),
            ));
            parent.spawn((
                Mesh3d(grip),
                MeshMaterial3d(shell),
                Transform::from_xyz(0., 0.018, -0.72).with_rotation(Quat::from_rotation_x(PI / 2.)),
            ));
            parent.spawn((
                Mesh3d(light),
                MeshMaterial3d(led),
                Transform::from_xyz(0., 0.124, -0.65),
            ));
            parent.spawn((
                Mesh3d(sleeve),
                MeshMaterial3d(rubber.clone()),
                Transform::from_xyz(0., 0.025, -1.15).with_rotation(Quat::from_rotation_x(PI / 2.)),
            ));
            for i in 0..5 {
                parent.spawn((
                    Mesh3d(rib.clone()),
                    MeshMaterial3d(seam.clone()),
                    Transform::from_xyz(0., 0.025, -1.09 - i as f32 * 0.025)
                        .with_rotation(Quat::from_rotation_x(PI / 2.)),
                ));
            }
            parent.spawn((Mesh3d(cable), MeshMaterial3d(rubber), Transform::default()));
        });
}
