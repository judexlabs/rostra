import { describe, expect, it } from 'vite-plus/test';
import { parseCargoWorkspaceVersion } from './cargo-version.ts';
import { ROSTRA_SITE_DATA } from './site-data.ts';

describe('parseCargoWorkspaceVersion', () => {
  it('parses [workspace.package].version with double or single quotes and ignores comments', () => {
    expect(
      parseCargoWorkspaceVersion('[workspace]\n[workspace.package]\nversion = "0.1.0" # rc\n'),
    ).toBe('0.1.0');
    expect(parseCargoWorkspaceVersion("[workspace.package]\nversion = '1.2.3'\n")).toBe('1.2.3');
  });

  it('throws when [workspace.package] or version is missing or empty', () => {
    expect(() => parseCargoWorkspaceVersion('[package]\nversion = "0.1.0"\n')).toThrow(
      /Missing \[workspace\.package\]/,
    );
    expect(() => parseCargoWorkspaceVersion('[workspace.package]\nedition = "2024"\n')).toThrow(
      /Missing version field/,
    );
    expect(() => parseCargoWorkspaceVersion('[workspace.package]\nversion = "  "\n')).toThrow(
      /Empty version/,
    );
  });
});

describe('ROSTRA_SITE_DATA', () => {
  it('loads same-repo versions, 18 rules, 12 benchmark tasks, 10 CLI subcommands, and 8 MCP tools', () => {
    expect(ROSTRA_SITE_DATA.cliVersion).toBe('0.1.0');
    expect(ROSTRA_SITE_DATA.sdkVersion).toBe('0.1.0');
    expect(ROSTRA_SITE_DATA.sdkPackageName).toBe('@judexlabs/rostra');
    expect(ROSTRA_SITE_DATA.rules).toHaveLength(18);
    expect(ROSTRA_SITE_DATA.rules.filter((rule) => rule.autofixable)).toHaveLength(4);
    expect(ROSTRA_SITE_DATA.rules.filter((rule) => rule.category === 'geom')).toHaveLength(4);
    expect(ROSTRA_SITE_DATA.rules.filter((rule) => rule.category === 'spatial')).toHaveLength(5);
    expect(ROSTRA_SITE_DATA.rules.filter((rule) => rule.category === 'frame')).toHaveLength(4);
    expect(ROSTRA_SITE_DATA.rules.filter((rule) => rule.category === 'continuity')).toHaveLength(5);
    expect(ROSTRA_SITE_DATA.benchmarkTasks).toHaveLength(12);
    expect(ROSTRA_SITE_DATA.cliSubcommands).toHaveLength(10);
    expect(ROSTRA_SITE_DATA.mcpTools).toHaveLength(8);
    expect(ROSTRA_SITE_DATA.profiles).toHaveLength(4);
    expect(ROSTRA_SITE_DATA.controlPackChannels).toHaveLength(5);
  });
});
