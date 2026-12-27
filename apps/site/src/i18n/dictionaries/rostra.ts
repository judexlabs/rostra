import type { InstallTabId } from '@/data/rostra-install';
import { ROSTRA_SITE_DATA } from '@/data/site-data';
import type { Locale } from '@/i18n/locales';

interface PillarCopy {
  readonly title: string;
  readonly body: string;
}

interface ExitCodeCopy {
  readonly meaning: string;
  readonly detail: string;
}

interface InstallTabCopy {
  readonly label: string;
  readonly commandLabel: string;
  readonly secondaryLabel: string;
  readonly note: string;
}

export interface RostraDictionary {
  readonly metaTitle: string;
  readonly metaDescription: string;
  readonly hero: {
    readonly heading: string;
    readonly lead: string;
    readonly installCta: string;
    readonly showcaseCta: string;
    readonly docsCta: string;
    readonly metaLine: string;
  };
  readonly showcasePreview: {
    readonly heading: string;
    readonly lead: string;
    readonly viewAllCta: string;
    readonly inspectLabel: string;
  };
  readonly pipeline: {
    readonly heading: string;
    readonly lead: string;
    readonly pillars: Readonly<Record<'ir' | 'gate' | 'render' | 'mcp', PillarCopy>>;
  };
  readonly contract: {
    readonly heading: string;
    readonly lead: string;
    readonly controlPackHeading: string;
    readonly controlPackLead: string;
    readonly exitCodesHeading: string;
    readonly exitCodeCol: string;
    readonly meaningCol: string;
    readonly detailCol: string;
    readonly controlPackKinds: Readonly<
      Record<'metadata' | 'rgba' | 'l16' | 'rgb' | 'jsonl', string>
    >;
    readonly exitCodes: Readonly<
      Record<'pass' | 'gate' | 'env' | 'sec' | 'ffmpeg' | 'gpu' | 'font', ExitCodeCopy>
    >;
  };
  readonly install: {
    readonly heading: string;
    readonly lead: string;
    readonly docsLinksHeading: string;
    readonly docsLinks: {
      readonly overview: string;
      readonly rules: string;
      readonly sceneIr: string;
      readonly mcp: string;
    };
  };
  readonly installer: {
    readonly tabsAria: string;
    readonly copyCommand: string;
    readonly copySnippet: string;
    readonly tabCommandAriaSuffix: string;
    readonly tabSecondaryAriaSuffix: string;
    readonly footerNotice: string;
    readonly docsLinkLabel: string;
    readonly tabs: Readonly<Record<InstallTabId, InstallTabCopy>>;
  };
}

const ruleCount = ROSTRA_SITE_DATA.rules.length;
const cliCount = ROSTRA_SITE_DATA.cliSubcommands.length;
const mcpCount = ROSTRA_SITE_DATA.mcpTools.length;
const benchCount = ROSTRA_SITE_DATA.benchmarkTasks.length;

const ROSTRA_DICTIONARY: Readonly<Record<Locale, RostraDictionary>> = {
  en: {
    metaTitle: 'Rostra — Deterministic 2D/2.5D/3D Video Compiler & Continuity Gate',
    metaDescription:
      'Compile declarative Scene IR v1 JSON into frame-accurate 2D/2.5D/3D renders, enforce 18 deterministic continuity gates, cache frames with BLAKE3, and export 5-channel Control Packs.',
    hero: {
      heading: 'Deterministic staging and rendering for coding agents.',
      lead: 'Rostra compiles declarative Scene IR v1 JSON into frame-accurate 2D, 2.5D, and 3D renders, enforces 18 deterministic geometry, spatial, framing, and continuity rules, caches frames with BLAKE3, and streams 5-channel Control Packs through a single Rust CLI or sandboxed stdio MCP server.',
      installCta: 'Build from Source',
      showcaseCta: 'Explore Showcase',
      docsCta: 'Read Docs',
      metaLine: `v${ROSTRA_SITE_DATA.cliVersion} source-only · ${ruleCount} rules · ${cliCount} CLI subcommands · ${mcpCount} MCP tools · ${benchCount} benchmarks · MIT / CC BY 4.0`,
    },
    showcasePreview: {
      heading: 'Rendered outputs across 2D, 3D & Hybrid',
      lead: 'Every clip below is compiled offline by the native Rostra CLI with zero gate errors or warnings. Inspect aligned Control Pack passes, drag 360° PBR turntables, and copy the Scene IR or TypeScript SDK source.',
      viewAllCta: 'Open interactive showcase',
      inspectLabel: 'Inspect',
    },
    pipeline: {
      heading: 'Closed-loop stage compilation',
      lead: 'Turn fragile shot scripts into an auditable compiler loop: author -> check -> inspect / fix -> preview -> render / export.',
      pillars: {
        ir: {
          title: 'Scene IR v1 & Kinematics',
          body: 'JSON Schema validation, 4 delivery profiles, single-pass topological constraints (on_ground, on_top_of, attach_to, face_target, frame_subject), integer-frame timelines, and locked actor mask palettes.',
        },
        gate: {
          title: '18-Rule Continuity Gate',
          body: 'Static watertightness, outward normals, rig bindings, collision clearances, safe areas, pixel-level occlusion visibility, WCAG caption contrast, 180-degree axis, jump cuts, and audio/viseme bounds with 4 conservative autofixers.',
        },
        render: {
          title: 'Headless wgpu / Vello & Cache',
          body: 'Toon clean, Sobel-outlined editorial, and minimal-PBR beauty passes with automatic CPU software fallback (vello_cpu), BLAKE3 incremental frame caching including font-byte invalidation, and optional ffmpeg stdin piping.',
        },
        mcp: {
          title: 'Control Packs & Sandboxed MCP',
          body: 'Stream 1-indexed 5-channel Control Packs (beauty, depth, normal, mask, OpenPose BODY_18) alongside JSONL pose/camera logs, driven by 10 CLI subcommands or 8 workspace-sandboxed stdio MCP tools.',
        },
      },
    },
    contract: {
      heading: 'Control Pack & exit-code contract',
      lead: 'Deterministic machine interfaces for downstream ControlNet pipelines, CI jobs, and coding-agent tool loops.',
      controlPackHeading: '5-channel Control Pack layout',
      controlPackLead:
        'Emitted by ControlPackWriter with 6-digit 1-indexed frames (000001.png, ...) and aligned JSONL records.',
      exitCodesHeading: 'Exit & environment codes',
      exitCodeCol: 'Code',
      meaningCol: 'Status',
      detailCol: 'Trigger condition',
      controlPackKinds: {
        metadata: 'schemaVersion, fps, resolution, frameHashes, backend, resolvedFonts',
        rgba: 'RGBA beauty pass PNG frames',
        l16: '16-bit grayscale depth PNG frames',
        rgb: 'World/view normal, deterministic ID mask, or OpenPose BODY_18 RGB frames',
        jsonl: 'Per-frame BODY_18 keypoints or camera intrinsics/extrinsics',
      },
      exitCodes: {
        pass: {
          meaning: 'Pass',
          detail: 'Gate passed and command completed cleanly.',
        },
        gate: {
          meaning: 'Gate failure',
          detail:
            'Deterministic rule error, --max-warnings exceeded, or watertight export rejection.',
        },
        env: {
          meaning: 'Input / Env error',
          detail:
            'Parse failure, missing asset, governance lock, sandbox escape, or strict env/GPU failure.',
        },
        sec: {
          meaning: 'Sandbox violation',
          detail:
            'Path, symlink, glTF external URI, font dir, cache dir, or MCP ffmpeg_path override escaped workspace root.',
        },
        ffmpeg: {
          meaning: 'ffmpeg unavailable',
          detail:
            'Missing or invalid ffmpeg under --strict-env (non-strict renders emit PNG frames instead).',
        },
        gpu: {
          meaning: 'Software GPU rejected',
          detail:
            'No hardware adapter found under --strict-gpu (non-strict falls back automatically).',
        },
        font: {
          meaning: 'Strict font failure',
          detail: 'Font fallback or missing glyph triggered under --strict-env.',
        },
      },
    },
    install: {
      heading: 'Get started from source',
      lead: `Rostra ${ROSTRA_SITE_DATA.cliVersion} is currently pre-release (source-only). Build the Rust CLI from source today; prebuilt GitHub Releases, crates.io, and npm packages are not yet published.`,
      docsLinksHeading: 'Documentation shortcuts',
      docsLinks: {
        overview: 'Overview',
        rules: '18 Gate Rules',
        sceneIr: 'Scene IR v1',
        mcp: 'MCP & Plugins',
      },
    },
    installer: {
      tabsAria: 'Installation and setup methods',
      copyCommand: 'Copy command',
      copySnippet: 'Copy snippet',
      tabCommandAriaSuffix: 'primary command',
      tabSecondaryAriaSuffix: 'secondary snippet',
      footerNotice: 'Pre-release 0.1.0 · source-only · no telemetry',
      docsLinkLabel: 'Open full installation guide',
      tabs: {
        source: {
          label: 'Cargo (Source)',
          commandLabel: 'Install CLI from checkout (Rust >= 1.88, edition 2024)',
          secondaryLabel: 'Initialize, check, inspect, and render a starter hybrid project',
          note: 'ffmpeg and a hardware GPU are optional: non-strict renders emit lossless PNG frames and fall back to CPU software rendering automatically.',
        },
        mcp: {
          label: 'MCP Server',
          commandLabel: 'Run workspace-sandboxed stdio MCP server',
          secondaryLabel: 'Harness configuration (plugins/rostra/.mcp.json)',
          note: 'All MCP paths, glTF external URIs, fonts, cache, and symlink destinations are strictly confined to the workspace root (RST-SEC-001).',
        },
        sdk: {
          label: 'TS SDK (Local)',
          commandLabel: 'Verify @judexlabs/rostra inside this workspace',
          secondaryLabel: 'Immutable Scene IR v1 builder example',
          note: 'Not yet published to npm; consume directly from packages/rostra-sdk inside the repository.',
        },
        release: {
          label: 'install.sh (Preview)',
          commandLabel: 'Dry-run POSIX installer target preview',
          secondaryLabel: 'Install command once rostra@0.1.0 is published',
          note: 'Prebuilt release archives are not published yet. install.sh verifies mandatory SHA-256 digests and inspects tar entry types before extraction.',
        },
      },
    },
  },
  'zh-cn': {
    metaTitle: 'Rostra — 确定性 2D/2.5D/3D 视频编译器与连续性门禁',
    metaDescription:
      '将声明式 Scene IR v1 JSON 编译为帧级可复现的 2D/2.5D/3D 画面，执行 18 条确定性连续性门禁，基于 BLAKE3 增量缓存并流式导出 5 通道 Control Pack。',
    hero: {
      heading: '面向编码 Agent 的确定性制片与渲染内核。',
      lead: 'Rostra 将声明式 Scene IR v1 JSON 编译为帧级可复现的 2D、2.5D 与 3D 画面，内置 18 条几何、空间、构图与连续性确定性规则、BLAKE3 帧级增量缓存与 5 通道 Control Pack 流式导出，通过单一 Rust CLI 或工作区沙箱 stdio MCP 服务运行。',
      installCta: '从源码构建',
      showcaseCta: '查看成品展示',
      docsCta: '阅读文档',
      metaLine: `v${ROSTRA_SITE_DATA.cliVersion} 源码构建 · ${ruleCount} 条规则 · ${cliCount} 个 CLI 子命令 · ${mcpCount} 个 MCP 工具 · ${benchCount} 道基准题 · MIT / CC BY 4.0`,
    },
    showcasePreview: {
      heading: '2D、3D 与混合管线真实成品',
      lead: '下方画面全部由原生 Rostra CLI 离线编译产出，且 18 条连续性门禁零报错零警告。可进入交互检视台逐帧查看 Control Pack 通道、拖拽 360° PBR 转盘并复制 Scene IR / TS SDK 源码。',
      viewAllCta: '打开交互成品展示',
      inspectLabel: '检视',
    },
    pipeline: {
      heading: '闭环确定性制片编译',
      lead: '把脆弱的一次性渲染脚本收敛为可审计的编译器闭环：编写 → 门禁校验 → 检查 / 修复 → 预览 → 渲染 / 导出。',
      pillars: {
        ir: {
          title: 'Scene IR v1 与运动学',
          body: 'JSON Schema 校验、4 套交付配置、单遍拓扑约束求解（on_ground、on_top_of、attach_to、face_target、frame_subject）、整数帧时间轴与锁定角色 Mask 色板。',
        },
        gate: {
          title: '18 条连续性门禁',
          body: '覆盖水密流形、法线朝向、骨骼绑定、穿模净空、安全区、像素级遮挡可见度、WCAG 字幕对比度、180° 轴线、跳切与口型边界，支持 4 条保守自动修复规则。',
        },
        render: {
          title: '无头 wgpu / Vello 与缓存',
          body: '支持 Toon Clean、Sobel 描边 Editorial 与 Minimal PBR 三种着色预设，无硬件 GPU 时自动回退软件适配器（vello_cpu）；BLAKE3 缓存涵盖字体字节变更失效，并支持 ffmpeg 管道直出视频。',
        },
        mcp: {
          title: 'Control Pack 与沙箱 MCP',
          body: '流式输出 1 起始 6 位帧编号的 5 通道 Control Pack（beauty、depth、normal、mask、OpenPose BODY_18）与 pose/camera JSONL，提供 10 个 CLI 子命令与 8 个沙箱 MCP 工具。',
        },
      },
    },
    contract: {
      heading: 'Control Pack 与退出码契约',
      lead: '为下游 ControlNet 工作流、CI 门禁与编码 Agent 工具调用提供稳定确定的机器接口。',
      controlPackHeading: '5 通道 Control Pack 目录契约',
      controlPackLead:
        '由 ControlPackWriter 流式写入，帧文件名按 1 起始 6 位数字对齐（000001.png, ...）并附带 JSONL 日志。',
      exitCodesHeading: '退出码与环境错误码',
      exitCodeCol: '代码',
      meaningCol: '状态',
      detailCol: '触发条件',
      controlPackKinds: {
        metadata: 'schemaVersion、fps、分辨率、frameHashes、渲染后端与 resolvedFonts',
        rgba: 'RGBA 最终画面 PNG 序列帧',
        l16: '16-bit 灰度深度图 PNG 序列帧',
        rgb: '世界/视图法线、确定性 ID 蒙版或 OpenPose BODY_18 骨架图',
        jsonl: '逐帧 BODY_18 关键点或相机内外参 JSONL 记录',
      },
      exitCodes: {
        pass: {
          meaning: '通过',
          detail: '门禁校验通过且命令执行成功。',
        },
        gate: {
          meaning: '门禁失败',
          detail: '命中 error 级别规则、超出 --max-warnings 阈值或导出水密校验失败。',
        },
        env: {
          meaning: '输入 / 环境错误',
          detail: '解析错误、资源缺失、治理策略拦截、沙箱越界或严格模式环境/GPU 检查失败。',
        },
        sec: {
          meaning: '沙箱越界拒绝',
          detail:
            '路径、软链接、glTF 外部 URI、字体目录、缓存目录或 MCP ffmpeg_path 覆盖逃逸出工作区根目录。',
        },
        ffmpeg: {
          meaning: 'ffmpeg 不可用',
          detail: '在 --strict-env 下找不到有效 ffmpeg（默认非严格模式自动降级输出 PNG 序列帧）。',
        },
        gpu: {
          meaning: '拒绝软件渲染',
          detail: '在 --strict-gpu 下无可用硬件 GPU（默认非严格模式自动回退软件适配器）。',
        },
        font: {
          meaning: '严格字体校验失败',
          detail: '在 --strict-env 下触发字体回退或缺少字形。',
        },
      },
    },
    install: {
      heading: '从源码开始使用',
      lead: `Rostra ${ROSTRA_SITE_DATA.cliVersion} 目前处于预发布阶段（源码构建）。请直接从仓库源码编译 Rust CLI；GitHub Releases 预编译包、crates.io 与 npm 包尚未发布。`,
      docsLinksHeading: '文档快捷入口',
      docsLinks: {
        overview: '文档概览',
        rules: '18 条规则',
        sceneIr: 'Scene IR v1',
        mcp: 'MCP 与插件',
      },
    },
    installer: {
      tabsAria: '安装与接入方式',
      copyCommand: '复制命令',
      copySnippet: '复制代码片段',
      tabCommandAriaSuffix: '主命令',
      tabSecondaryAriaSuffix: '示例片段',
      footerNotice: '预发布 0.1.0 · 源码构建 · 零遥测',
      docsLinkLabel: '查看完整安装与环境指南',
      tabs: {
        source: {
          label: 'Cargo（源码）',
          commandLabel: '从仓库源码安装 CLI（需 Rust >= 1.88，edition 2024）',
          secondaryLabel: '初始化、校验、检查并渲染混合示例工程',
          note: 'ffmpeg 与硬件 GPU 均为可选：非严格模式下会自动输出无损 PNG 序列帧并回退至 CPU 软件渲染。',
        },
        mcp: {
          label: 'MCP 服务',
          commandLabel: '启动工作区沙箱 stdio MCP 服务',
          secondaryLabel: '宿主配置（plugins/rostra/.mcp.json）',
          note: '所有 MCP 路径参数、glTF 外部 URI、字体、缓存及软链接目标均被严格限制在工作区根目录内（RST-SEC-001）。',
        },
        sdk: {
          label: 'TS SDK（本地）',
          commandLabel: '在仓库工作区内校验 @judexlabs/rostra',
          secondaryLabel: '不可变 Scene IR v1 构造器示例',
          note: '尚未发布至 npm；目前在仓库内通过 packages/rostra-sdk 工作区直接使用。',
        },
        release: {
          label: 'install.sh（预览）',
          commandLabel: '预览 POSIX 安装脚本解析的目标与 URL',
          secondaryLabel: 'rostra@0.1.0 正式发布后的安装命令',
          note: '预编译发布包尚未上线。install.sh 在解包前强制校验 SHA-256 并检查 tar 条目类型。',
        },
      },
    },
  },
};

export function getRostraDictionary(locale: Locale): RostraDictionary {
  return ROSTRA_DICTIONARY[locale];
}
