import { resolveUpstreamCount } from '@/lib/upstream-markdown';

export interface UpstreamCountProps {
  readonly source: 'rostra';
  readonly metric:
    | 'rules'
    | 'geomRules'
    | 'spatialRules'
    | 'frameRules'
    | 'continuityRules'
    | 'autofixRules'
    | 'mcpTools'
    | 'cliSubcommands'
    | 'benchmarkTasks'
    | 'profiles';
}

export function UpstreamCount({ source, metric }: UpstreamCountProps) {
  return <span className="tabular-nums">{resolveUpstreamCount(source, metric)}</span>;
}
