# Anatomical mesh attribution

BodyParts3D, © The Database Center for Life Science (DBCLS).
Original dataset authors include Kousaku Okubo and the BodyParts3D project.

- Original dataset: https://lifesciencedb.jp/bp3d/
- Archive and current licence: https://dbarchive.biosciencedbc.jp/en/bodyparts3d/lic.html
- Legacy source licence: https://lifesciencedb.jp/bp3d/info_en/license/index.html
- Download mirror: https://github.com/olivercase/body_parts_3d_api
- Individual mesh URLs and SHA-256 digests: `sources.json`

The downloaded mesh mirror specifies **Creative Commons Attribution-ShareAlike 2.1 Japan** for its BodyParts3D 4.3 meshes. We retain that licence for the derived mesh bundle (`anatomy.bin`, `anatomy.json`) and preserve attribution. Licence: https://creativecommons.org/licenses/by-sa/2.1/jp/

The current official DBCLS archive separately publishes BodyParts3D under CC Attribution 4.0 International (licence page updated 2025-02-27). No Z-Anatomy or other third-party meshes are used in this bundle.

## Modifications

The source OBJ surfaces were converted to an indexed binary buffer, rotated from Z-up to Y-up, translated so the head centre is near the viewer origin, and scaled from millimetres to 100 mm per viewer unit. The skin surface was cropped to the head with a short neck at viewer Y = -1.65, and cranial scalp and face/neck were combined into a single transparent head surface after exact plane clipping; the neck opening was capped, and all shoulders and body geometry was discarded; new boundary vertices and interpolated normals were added at intersections. Vertex coordinates, normals and triangle detail were otherwise preserved; no synthetic cortex, subdivision or decimation was used. Render materials and regional colours are assigned by the application and do not indicate measured tissue properties.

This is reference adult anatomy, not a reconstruction of an individual patient. The bundle contains the head surface with a capped short neck, skull bones, cortical regions and selected deep brain structures, ventricles, cerebellum and brainstem. It does not contain every microscopic structure, every anatomical system, patient registration, or a physical field solution.

The conversion tool is `tools/build_anatomy.py` and the exact selected meshes are listed in `anatomy.json`.
