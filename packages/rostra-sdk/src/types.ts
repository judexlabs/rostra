export interface Buildable<T> {
  build(): T;
}

export type AssetSpec =
  | {
      id: string;
      type: 'parametric_3d';
      primitive?: 'box' | 'cylinder' | 'sphere' | 'capsule' | 'extrude_2d' | 'revolve_2d';
      size?: [number, number, number];
      radius?: number;
      height?: number;
      segments?: number;
      profile2d?: [number, number][];
      extrudeDepth?: number;
      bevel?: {
        radius: number;
        segments?: number;
        selector?: string;
      };
      chamfer?: number;
      offset?: [number, number, number];
      rotationDeg?: [number, number, number];
      semanticSelector?: string;
      op?: 'union' | 'diff' | 'intersect';
      children?: ParametricNodeShape[];
      material?: MaterialShape;
      closed?: boolean;
      missingFaces?: string[];
      outwardWinding?: boolean;
      contentHash?: string;
    }
  | {
      id: string;
      type: 'stylized_humanoid';
      heightMeters: number;
      headRatio?: number;
      bodyType?: string;
      hairPreset?: string;
      outfitPreset?: string;
      palette?: {
        skin?: string;
        hair?: string;
        primary?: string;
        secondary?: string;
        accent?: string;
      };
      accessories?: string[];
      faceStyle?: string;
      contentHash?: string;
    }
  | {
      id: string;
      type: 'puppet_2d';
      svgPath?: string;
      inlineSvg?: string;
      contentHash?: string;
      widthPx?: number;
      heightPx?: number;
      joints?: {
        name: string;
        parent?: string;
        pivot?: [number, number];
        minAngleDeg?: number;
        maxAngleDeg?: number;
      }[];
      variants?: Record<string, string[]>;
      cardMode?: boolean;
    }
  | {
      id: string;
      type: 'vector_2d';
      svgPath?: string;
      inlineSvg?: string;
      contentHash?: string;
      widthPx?: number;
      heightPx?: number;
      cardMode?: boolean;
    }
  | {
      id: string;
      type: 'typography';
      text: string;
      fontFamily?: string;
      fontPath?: string;
      fontSizePx?: number;
      color?: string;
      backingColor?: string;
      cardMode?: boolean;
      contentHash?: string;
    };

interface MaterialShape {
  color?: string;
  metallic?: number;
  roughness?: number;
  emissive?: string;
}

interface ParametricNodeShape {
  primitive?: 'box' | 'cylinder' | 'sphere' | 'capsule' | 'extrude_2d' | 'revolve_2d';
  size?: [number, number, number];
  radius?: number;
  height?: number;
  segments?: number;
  profile2d?: [number, number][];
  extrudeDepth?: number;
  offset?: [number, number, number];
  rotationDeg?: [number, number, number];
  bevel?: {
    radius: number;
    segments?: number;
    selector?: string;
  };
  chamfer?: number;
  op?: 'union' | 'diff' | 'intersect';
  children?: ParametricNodeShape[];
  semanticSelector?: string;
  material?: MaterialShape;
  closed?: boolean;
  missingFaces?: string[];
  outwardWinding?: boolean;
}

export type ConstraintSpec =
  | {
      type: 'on_ground';
      entityId: string;
      mode?: 'per_frame' | 'rest';
      airborne?: boolean;
    }
  | {
      type: 'on_top_of';
      entityId: string;
      supportId: string;
      offset?: [number, number, number];
    }
  | {
      type: 'attach_to';
      entityId: string;
      parentId: string;
      bone?: string;
      semanticFace?: string;
      offset?: [number, number, number];
      rotationDeg?: [number, number, number];
    }
  | {
      type: 'face_target';
      entityId: string;
      targetId: string;
    }
  | {
      type: 'frame_subject';
      actorId: string;
      scale: 'ecu' | 'cu' | 'mcu' | 'ms' | 'ws';
      ruleOfThirds?: [number, number];
      padding?: number;
    }
  | {
      type: 'keep_clearance';
      entityA: string;
      entityB: string;
      minMeters: number;
    }
  | {
      type: 'avoid_occlusion';
      subjectId: string;
      minVisibility?: number;
    };

interface TransformKeyframe {
  frame: number;
  position?: [number, number, number];
  rotationDeg?: [number, number, number];
  rotationQuat?: [number, number, number, number];
  scale?: [number, number, number];
  easing?: 'linear' | 'ease_in' | 'ease_out' | 'ease_in_out' | 'step';
  teleport?: boolean;
}

interface BoneKeyframe {
  frame: number;
  rotationDeg?: [number, number, number];
  rotationQuat?: [number, number, number, number];
  easing?: 'linear' | 'ease_in' | 'ease_out' | 'ease_in_out' | 'step';
}

interface VariantKeyframe {
  frame: number;
  slot: string;
  value: string;
}

export interface ShotSpec {
  id: string;
  durationFrames?: number;
  audioCueStartMs?: number;
  audioCueEndMs?: number;
  scale?: 'ecu' | 'cu' | 'mcu' | 'ms' | 'ws';
  primarySubject?: string;
  allowAxisCross?: boolean;
  camera: {
    mode: 'static' | 'dolly' | 'pan' | 'orbit' | 'arc' | 'auto_frame' | 'orthographic';
    position?: [number, number, number];
    target?: [number, number, number];
    up?: [number, number, number];
    fovDeg?: number;
    depthRange?: [number, number];
    easing?: 'linear' | 'ease_in' | 'ease_out' | 'ease_in_out' | 'step';
    endPosition?: [number, number, number];
    endTarget?: [number, number, number];
    orbitCenter?: [number, number, number];
    orbitRadius?: number;
    startAngleDeg?: number;
    endAngleDeg?: number;
    subjectId?: string;
    scale?: 'ecu' | 'cu' | 'mcu' | 'ms' | 'ws';
    ruleOfThirds?: [number, number];
    orthoHeight?: number;
    keyframes?: {
      frame: number;
      position?: [number, number, number];
      target?: [number, number, number];
      fovDeg?: number;
      easing?: 'linear' | 'ease_in' | 'ease_out' | 'ease_in_out' | 'step';
    }[];
  };
  stage: {
    entityId: string;
    actorId?: string;
    assetId?: string;
    heightMeters?: number;
    maskColorHex?: string;
    costumeId?: string;
    role?: 'hero' | 'prop' | 'floor' | 'backdrop' | 'background';
    contactIntent?: 'rest' | 'sit' | 'hold';
    position?: [number, number, number];
    rotationDeg?: [number, number, number];
    rotationQuat?: [number, number, number, number];
    scale?: [number, number, number];
    visible?: boolean;
    teleport?: boolean;
    keyframes?: TransformKeyframe[];
    actions?: {
      primitive:
        | 'idle_breath'
        | 'walk_cycle'
        | 'wave'
        | 'point_at'
        | 'nod'
        | 'shake_head'
        | 'sit'
        | 'turn_to'
        | 'hold_prop'
        | 'present_gesture';
      startFrame?: number;
      endFrame: number;
      weight?: number;
      targetId?: string;
      speed?: number;
    }[];
    boneKeyframes?: Record<string, BoneKeyframe | BoneKeyframe[]>;
    expressions?: Record<string, number>;
    variants?: Record<string, string>;
    variantKeyframes?: VariantKeyframe[];
  }[];
  exemptPairs?: [string, string][];
  captions?: {
    text: string;
    startFrame: number;
    endFrame: number;
    assetId?: string;
  }[];
}

export interface SceneIr {
  schemaVersion: '1.0';
  project: {
    name: string;
    profile: 'short-vertical' | 'cinematic-16x9' | 'product-showcase' | 'control-pack';
    seed: number;
    fps: number;
    resolution: [number, number];
    pixelsPerUnit: number;
    audioTrack?: string;
    fontDirs?: string[];
  };
  look?: {
    preset?: 'toon-clean' | 'toon-editorial' | 'minimal-pbr';
    toneMapping?: 'agx' | 'linear' | 'reinhard';
    lighting?: 'studio-three-point' | 'soft-daylight' | 'rim-dramatic' | 'flat';
    backgroundColor?: string;
    outline?: {
      enabled?: boolean;
      widthPx?: number;
      color?: string;
    };
  };
  assets: AssetSpec[];
  cast: {
    actorId: string;
    assetId: string;
    heightMeters: number;
    maskColorHex?: string;
    allowedCostumes?: string[];
  }[];
  constraints: ConstraintSpec[];
  shots: ShotSpec[];
  outputs?: {
    beauty?: {
      format?: string;
      path?: string;
    };
    controlPack?: {
      enabled?: boolean;
      dir?: string;
      channels?: string[];
    };
  };
  exemptPairs?: [string, string][];
}
