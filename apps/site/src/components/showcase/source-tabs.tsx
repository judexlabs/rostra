import { CheckCircle2Icon } from 'lucide-react';
import { CopyButton } from '@/components/shell/copy-button';
import { Badge } from '@/components/ui/badge';
import { Card, CardContent } from '@/components/ui/card';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs';
import type { ShowcaseExample } from '@/data/showcase';
import { getCommonDictionary } from '@/i18n/dictionaries/common';
import type { ShowcaseDictionary } from '@/i18n/dictionaries/showcase';
import type { Locale } from '@/i18n/locales';

export interface SourceTabsProps {
  readonly example: ShowcaseExample;
  readonly locale: Locale;
  readonly dict: ShowcaseDictionary;
}

export function SourceTabs({ example, locale, dict }: SourceTabsProps) {
  const common = getCommonDictionary(locale);
  const { cliCommands } = example.sources;
  const cmdRows = [
    { label: dict.tabs.cmdCheck, cmd: cliCommands.check },
    ...(cliCommands.inspect ? [{ label: dict.tabs.cmdInspect, cmd: cliCommands.inspect }] : []),
    { label: dict.tabs.cmdRender, cmd: cliCommands.render },
    ...(cliCommands.exportScene
      ? [{ label: dict.tabs.cmdExportScene, cmd: cliCommands.exportScene }]
      : []),
    ...(cliCommands.exportModel
      ? [{ label: dict.tabs.cmdExportModel, cmd: cliCommands.exportModel }]
      : []),
  ];

  return (
    <Tabs defaultValue="gate" className="w-full gap-3">
      <TabsList
        aria-label={dict.tabs.aria}
        className="w-full justify-start overflow-x-auto sm:w-fit"
      >
        <TabsTrigger value="gate">{dict.tabs.gate}</TabsTrigger>
        <TabsTrigger value="json">{dict.tabs.sceneJson}</TabsTrigger>
        <TabsTrigger value="sdk">{dict.tabs.sdkTs}</TabsTrigger>
        <TabsTrigger value="cli">{dict.tabs.cli}</TabsTrigger>
      </TabsList>

      <TabsContent value="gate">
        <Card>
          <CardContent className="flex flex-col gap-4 pt-5 text-sm">
            <div className="flex flex-wrap items-center gap-2.5">
              <Badge
                variant="outline"
                className="gap-1.5 border-emerald-500/30 bg-emerald-500/10 font-mono text-xs text-emerald-700 dark:text-emerald-400"
              >
                <CheckCircle2Icon className="size-3.5" aria-hidden="true" />
                <span>{dict.tabs.gatePass}</span>
              </Badge>
              <span className="text-xs text-muted-foreground">
                {dict.tabs.gateRulesSummary
                  .replace('{rules}', String(example.gateReport.rulesEvaluated))
                  .replace('{profile}', example.gateReport.profile)}
              </span>
            </div>

            <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
              <div className="rounded-lg border border-border bg-muted/30 px-3.5 py-2.5">
                <p className="text-xs text-muted-foreground">{dict.tabs.gateProfile}</p>
                <p className="mt-0.5 font-mono text-sm font-medium text-foreground">
                  {example.gateReport.profile}
                </p>
              </div>
              <div className="rounded-lg border border-border bg-muted/30 px-3.5 py-2.5">
                <p className="text-xs text-muted-foreground">{dict.tabs.gateErrors}</p>
                <p className="mt-0.5 font-mono text-sm font-medium text-foreground tabular-nums">
                  {example.gateReport.errorCount}
                </p>
              </div>
              <div className="rounded-lg border border-border bg-muted/30 px-3.5 py-2.5">
                <p className="text-xs text-muted-foreground">{dict.tabs.gateWarnings}</p>
                <p className="mt-0.5 font-mono text-sm font-medium text-foreground tabular-nums">
                  {example.gateReport.warnCount}
                </p>
              </div>
            </div>

            {example.gateReport.skippedChecks.length === 0 ? (
              <p className="text-xs text-muted-foreground">{dict.tabs.gateSkippedNone}</p>
            ) : (
              <div className="text-xs">
                <p className="font-mono font-medium text-foreground">
                  {dict.tabs.gateSkippedLabel}
                </p>
                <ul className="mt-1.5 space-y-1 text-muted-foreground">
                  {example.gateReport.skippedChecks.map((item) => (
                    <li key={item.ruleId} className="font-mono">
                      {item.ruleId} ({item.reason})
                    </li>
                  ))}
                </ul>
              </div>
            )}
          </CardContent>
        </Card>
      </TabsContent>

      <TabsContent value="json">
        <div className="relative overflow-hidden rounded-xl border border-border bg-card">
          <div className="flex items-center justify-between border-b border-border bg-muted/40 px-3.5 py-2">
            <span className="font-mono text-xs text-muted-foreground">
              examples/{example.slug}/rostra.scene.json
            </span>
            <CopyButton
              text={example.sources.sceneJson}
              label={common.copy.label}
              copiedLabel={common.copy.copied}
              errorLabel={common.copy.error}
              aria-label={dict.tabs.copyJson}
            />
          </div>
          <pre className="max-h-96 overflow-auto p-4 font-mono text-xs leading-relaxed text-foreground">
            <code>{example.sources.sceneJson}</code>
          </pre>
        </div>
      </TabsContent>

      <TabsContent value="sdk">
        <div className="relative overflow-hidden rounded-xl border border-border bg-card">
          <div className="flex items-center justify-between border-b border-border bg-muted/40 px-3.5 py-2">
            <span className="font-mono text-xs text-muted-foreground">
              examples/{example.slug}/scene.ts
            </span>
            <CopyButton
              text={example.sources.sdkTs}
              label={common.copy.label}
              copiedLabel={common.copy.copied}
              errorLabel={common.copy.error}
              aria-label={dict.tabs.copyTs}
            />
          </div>
          <pre className="max-h-96 overflow-auto p-4 font-mono text-xs leading-relaxed text-foreground">
            <code>{example.sources.sdkTs}</code>
          </pre>
        </div>
      </TabsContent>

      <TabsContent value="cli">
        <Card>
          <CardContent className="flex flex-col gap-3 pt-5">
            <p className="text-xs text-muted-foreground">{dict.tabs.cliNote}</p>
            <div className="flex flex-col gap-2.5">
              {cmdRows.map((row) => (
                <div
                  key={row.label}
                  className="flex flex-col gap-1.5 rounded-lg border border-border bg-muted/30 p-3 sm:flex-row sm:items-center sm:justify-between"
                >
                  <div className="min-w-0 flex-1">
                    <p className="text-[0.6875rem] font-medium text-muted-foreground">
                      {row.label}
                    </p>
                    <code className="mt-0.5 block overflow-x-auto font-mono text-xs text-foreground">
                      {row.cmd}
                    </code>
                  </div>
                  <CopyButton
                    text={row.cmd}
                    size="xs"
                    label={common.copy.label}
                    copiedLabel={common.copy.copied}
                    errorLabel={common.copy.error}
                    aria-label={`${dict.tabs.copyCmd}: ${row.label}`}
                  />
                </div>
              ))}
            </div>
          </CardContent>
        </Card>
      </TabsContent>
    </Tabs>
  );
}
