//! `rostra init` starter project generator (`2d`, `3d`, and `hybrid` templates).

use std::fs;

use rostra_ir::ProfileId;

use crate::cli::{InitArgs, TemplateArg};
use crate::error::{CliError, CliExit};

const PUPPET_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 180 260" width="180" height="260">
  <g data-layer="bg_aura" id="bg_aura">
    <ellipse cx="90" cy="130" rx="68" ry="102" fill="#232936" opacity="0.85"/>
  </g>
  <g data-part="torso" id="torso">
    <rect x="58" y="112" width="64" height="86" rx="20" fill="#e5e7eb"/>
    <rect x="74" y="128" width="32" height="10" rx="5" fill="#e04f3e"/>
  </g>
  <g data-part="arm_l" id="arm_l">
    <rect x="34" y="118" width="22" height="62" rx="11" fill="#d1d5db"/>
  </g>
  <g data-part="arm_r" id="arm_r">
    <rect x="124" y="118" width="22" height="62" rx="11" fill="#d1d5db"/>
  </g>
  <g data-part="head" id="head">
    <circle cx="90" cy="70" r="36" fill="#f3e5d8"/>
    <circle cx="77" cy="64" r="4" fill="#181c24"/>
    <circle cx="103" cy="64" r="4" fill="#181c24"/>
  </g>
  <g data-layer="mouth_neutral" id="mouth_neutral">
    <rect x="81" y="82" width="18" height="4" rx="2" fill="#181c24"/>
  </g>
  <g data-layer="mouth_happy" id="mouth_happy">
    <path d="M78 80 Q90 92 102 80" fill="none" stroke="#181c24" stroke-width="3.5" stroke-linecap="round"/>
  </g>
</svg>
"##;

pub fn run(args: InitArgs) -> Result<CliExit, CliError> {
    let profile: ProfileId = args.profile.into();
    fs::create_dir_all(&args.out).map_err(|e| CliError::io(args.out.display().to_string(), e))?;

    let toml_cfg = format!(
        "cache_dir = \".rostra/cache\"\ndefault_profile = \"{}\"\nmode = \"agent\"\n",
        profile.as_str()
    );
    let toml_path = args.out.join("rostra.toml");
    fs::write(&toml_path, toml_cfg)
        .map_err(|e| CliError::io(toml_path.display().to_string(), e))?;

    if matches!(args.template, TemplateArg::TwoD | TemplateArg::Hybrid) {
        let assets_dir = args.out.join("assets");
        fs::create_dir_all(&assets_dir)
            .map_err(|e| CliError::io(assets_dir.display().to_string(), e))?;
        let puppet_path = assets_dir.join("puppet.svg");
        fs::write(&puppet_path, PUPPET_SVG)
            .map_err(|e| CliError::io(puppet_path.display().to_string(), e))?;
    }

    let resolution = match profile {
        ProfileId::ShortVertical => [540, 960],
        ProfileId::Cinematic16x9 | ProfileId::ProductShowcase | ProfileId::ControlPack => {
            [640, 360]
        }
    };
    let scene_json = match args.template {
        TemplateArg::TwoD => template_2d_json(profile, resolution),
        TemplateArg::ThreeD => template_3d_json(profile, resolution),
        TemplateArg::Hybrid => template_hybrid_json(profile, resolution),
    };
    let scene_path = args.out.join("rostra.scene.json");
    fs::write(&scene_path, scene_json)
        .map_err(|e| CliError::io(scene_path.display().to_string(), e))?;

    println!(
        "Initialized Rostra {} project in {}",
        match args.template {
            TemplateArg::TwoD => "2d",
            TemplateArg::ThreeD => "3d",
            TemplateArg::Hybrid => "hybrid",
        },
        args.out.display()
    );
    Ok(CliExit::Pass)
}

fn template_2d_json(profile: ProfileId, res: [u32; 2]) -> String {
    let p = profile.as_str();
    let fps = profile.default_fps();
    let json = serde_json::json!({
        "schemaVersion": "1.0",
        "project": {
            "name": "rostra-starter-2d",
            "profile": p,
            "seed": 42,
            "fps": fps,
            "resolution": res,
            "pixelsPerUnit": 100.0
        },
        "look": {
            "preset": "toon-clean",
            "toneMapping": "agx",
            "lighting": "studio-three-point",
            "backgroundColor": "#181c24",
            "outline": { "enabled": true, "widthPx": 1.5, "color": "#0b0d12" }
        },
        "assets": [
            {
                "id": "puppet_host",
                "type": "puppet_2d",
                "svgPath": "assets/puppet.svg",
                "widthPx": 180.0,
                "heightPx": 260.0,
                "cardMode": false,
                "joints": [
                    { "name": "arm_l", "pivot": [45.0, 128.0], "minAngleDeg": -45.0, "maxAngleDeg": 45.0 },
                    { "name": "arm_r", "pivot": [135.0, 128.0], "minAngleDeg": -45.0, "maxAngleDeg": 45.0 }
                ],
                "variants": {
                    "mouth": ["mouth_neutral", "mouth_happy"]
                }
            },
            {
                "id": "caption_intro",
                "type": "typography",
                "text": "Rostra 2D Starter",
                "fontSizePx": 26.0,
                "color": "#ffffff",
                "backingColor": "#0f172ae6"
            }
        ],
        "cast": [],
        "constraints": [],
        "shots": [
            {
                "id": "shot_01",
                "durationFrames": 16,
                "scale": "ms",
                "primarySubject": "host",
                "camera": {
                    "mode": "orthographic",
                    "position": [0.0, 0.0, 5.0],
                    "target": [0.0, 0.0, 0.0],
                    "orthoHeight": 7.6,
                    "depthRange": [0.1, 20.0]
                },
                "stage": [
                    {
                        "entityId": "host",
                        "assetId": "puppet_host",
                        "role": "hero",
                        "position": [0.0, 0.2, 0.0],
                        "variants": { "mouth": "mouth_happy" }
                    }
                ],
                "captions": [
                    {
                        "text": "Rostra 2D Starter",
                        "startFrame": 0,
                        "endFrame": 16,
                        "assetId": "caption_intro"
                    }
                ]
            }
        ],
        "outputs": {
            "beauty": { "format": "mp4", "path": "out/final.mp4" },
            "controlPack": {
                "enabled": true,
                "dir": "out/control-pack",
                "channels": ["beauty", "depth", "normal", "mask", "pose", "camera"]
            }
        }
    });
    serde_json::to_string_pretty(&json).unwrap_or_default() + "\n"
}

fn template_3d_json(profile: ProfileId, res: [u32; 2]) -> String {
    let p = profile.as_str();
    let fps = profile.default_fps();
    let json = serde_json::json!({
        "schemaVersion": "1.0",
        "project": {
            "name": "rostra-starter-3d",
            "profile": p,
            "seed": 42,
            "fps": fps,
            "resolution": res,
            "pixelsPerUnit": 100.0
        },
        "look": {
            "preset": "toon-editorial",
            "toneMapping": "agx",
            "lighting": "studio-three-point",
            "backgroundColor": "#181c24",
            "outline": { "enabled": true, "widthPx": 1.6, "color": "#0b0d12" }
        },
        "assets": [
            {
                "id": "floor_slab",
                "type": "parametric_3d",
                "primitive": "box",
                "size": [10.0, 0.2, 10.0],
                "material": { "color": "#262c38", "roughness": 0.9, "metallic": 0.0 }
            },
            {
                "id": "hero_rig",
                "type": "stylized_humanoid",
                "heightMeters": 1.65,
                "headRatio": 0.26,
                "hairPreset": "short",
                "outfitPreset": "casual",
                "faceStyle": "minimal"
            },
            {
                "id": "pedestal",
                "type": "parametric_3d",
                "primitive": "box",
                "size": [0.46, 0.62, 0.46],
                "chamfer": 0.02,
                "material": { "color": "#e04f3e", "roughness": 0.45, "metallic": 0.1 }
            },
            {
                "id": "caption_intro",
                "type": "typography",
                "text": "Rostra 3D Starter",
                "fontSizePx": 26.0,
                "color": "#ffffff",
                "backingColor": "#0f172ae6"
            }
        ],
        "cast": [
            {
                "actorId": "lead",
                "assetId": "hero_rig",
                "heightMeters": 1.65,
                "maskColorHex": "#22c55e"
            }
        ],
        "constraints": [
            { "type": "on_ground", "entityId": "lead", "mode": "rest" },
            { "type": "on_ground", "entityId": "pedestal", "mode": "rest" },
            { "type": "avoid_occlusion", "subjectId": "lead", "minVisibility": 0.75 }
        ],
        "shots": [
            {
                "id": "shot_01",
                "durationFrames": 16,
                "scale": "ms",
                "primarySubject": "lead",
                "camera": {
                    "mode": "static",
                    "position": [0.15, 1.35, 5.8],
                    "target": [0.15, 0.85, 0.0],
                    "fovDeg": 42.0,
                    "depthRange": [0.5, 16.0]
                },
                "stage": [
                    {
                        "entityId": "floor",
                        "assetId": "floor_slab",
                        "role": "floor",
                        "position": [0.0, -0.1, 0.0]
                    },
                    {
                        "entityId": "lead",
                        "actorId": "lead",
                        "role": "hero",
                        "position": [-0.55, 0.0, 0.0],
                        "actions": [
                            { "primitive": "idle_breath", "startFrame": 0, "endFrame": 16 }
                        ]
                    },
                    {
                        "entityId": "pedestal",
                        "assetId": "pedestal",
                        "role": "prop",
                        "position": [0.75, 0.31, 0.0]
                    }
                ],
                "captions": [
                    {
                        "text": "Rostra 3D Starter",
                        "startFrame": 0,
                        "endFrame": 16,
                        "assetId": "caption_intro"
                    }
                ]
            }
        ],
        "outputs": {
            "beauty": { "format": "mp4", "path": "out/final.mp4" },
            "controlPack": {
                "enabled": true,
                "dir": "out/control-pack",
                "channels": ["beauty", "depth", "normal", "mask", "pose", "camera"]
            }
        }
    });
    serde_json::to_string_pretty(&json).unwrap_or_default() + "\n"
}

fn template_hybrid_json(profile: ProfileId, res: [u32; 2]) -> String {
    let p = profile.as_str();
    let fps = profile.default_fps();
    let json = serde_json::json!({
        "schemaVersion": "1.0",
        "project": {
            "name": "rostra-starter-hybrid",
            "profile": p,
            "seed": 42,
            "fps": fps,
            "resolution": res,
            "pixelsPerUnit": 100.0
        },
        "look": {
            "preset": "toon-editorial",
            "toneMapping": "agx",
            "lighting": "studio-three-point",
            "backgroundColor": "#181c24",
            "outline": { "enabled": true, "widthPx": 1.6, "color": "#0b0d12" }
        },
        "assets": [
            {
                "id": "floor_slab",
                "type": "parametric_3d",
                "primitive": "box",
                "size": [10.0, 0.2, 10.0],
                "material": { "color": "#262c38", "roughness": 0.9, "metallic": 0.0 }
            },
            {
                "id": "hero_rig",
                "type": "stylized_humanoid",
                "heightMeters": 1.65,
                "headRatio": 0.26,
                "hairPreset": "short",
                "outfitPreset": "casual",
                "faceStyle": "minimal"
            },
            {
                "id": "pedestal",
                "type": "parametric_3d",
                "primitive": "box",
                "size": [0.46, 0.62, 0.46],
                "chamfer": 0.02,
                "material": { "color": "#e04f3e", "roughness": 0.4, "metallic": 0.1 }
            },
            {
                "id": "sidekick_puppet",
                "type": "puppet_2d",
                "svgPath": "assets/puppet.svg",
                "widthPx": 140.0,
                "heightPx": 200.0,
                "cardMode": true,
                "variants": {
                    "mouth": ["mouth_neutral", "mouth_happy"]
                }
            },
            {
                "id": "caption_intro",
                "type": "typography",
                "text": "Rostra Hybrid Stage",
                "fontSizePx": 26.0,
                "color": "#ffffff",
                "backingColor": "#0f172ae6"
            }
        ],
        "cast": [
            {
                "actorId": "lead",
                "assetId": "hero_rig",
                "heightMeters": 1.65,
                "maskColorHex": "#22c55e"
            }
        ],
        "constraints": [
            { "type": "on_ground", "entityId": "lead", "mode": "rest" },
            { "type": "on_ground", "entityId": "pedestal", "mode": "rest" },
            { "type": "avoid_occlusion", "subjectId": "lead", "minVisibility": 0.75 }
        ],
        "shots": [
            {
                "id": "shot_01",
                "durationFrames": 16,
                "scale": "ms",
                "primarySubject": "lead",
                "camera": {
                    "mode": "static",
                    "position": [0.2, 1.35, 6.0],
                    "target": [0.2, 0.85, -0.1],
                    "fovDeg": 42.0,
                    "depthRange": [0.5, 16.0]
                },
                "stage": [
                    {
                        "entityId": "floor",
                        "assetId": "floor_slab",
                        "role": "floor",
                        "position": [0.0, -0.1, 0.0]
                    },
                    {
                        "entityId": "lead",
                        "actorId": "lead",
                        "role": "hero",
                        "position": [-0.85, 0.0, 0.0],
                        "actions": [
                            { "primitive": "idle_breath", "startFrame": 0, "endFrame": 16 }
                        ]
                    },
                    {
                        "entityId": "pedestal",
                        "assetId": "pedestal",
                        "role": "prop",
                        "position": [0.55, 0.31, 0.0]
                    },
                    {
                        "entityId": "sidekick",
                        "assetId": "sidekick_puppet",
                        "role": "prop",
                        "position": [1.85, 1.0, -0.6],
                        "variants": { "mouth": "mouth_happy" }
                    }
                ],
                "captions": [
                    {
                        "text": "Rostra Hybrid Stage",
                        "startFrame": 0,
                        "endFrame": 16,
                        "assetId": "caption_intro"
                    }
                ]
            }
        ],
        "outputs": {
            "beauty": { "format": "mp4", "path": "out/final.mp4" },
            "controlPack": {
                "enabled": true,
                "dir": "out/control-pack",
                "channels": ["beauty", "depth", "normal", "mask", "pose", "camera"]
            }
        }
    });
    serde_json::to_string_pretty(&json).unwrap_or_default() + "\n"
}
