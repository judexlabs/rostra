import '@testing-library/jest-dom/vitest';
import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vite-plus/test';
import { normalizeMdxToMarkdown } from '@/lib/mdx-markdown';
import { ProductVersion } from './product-version';
import { RuleIndexTable } from './rule-index-table';
import { UpstreamCount } from './upstream-count';

describe('MDX custom components and Markdown expansion', () => {
  it('renders same-repo versions, counts, and all 18 rules in RuleIndexTable', () => {
    render(
      <div>
        <ProductVersion product="rostra" artifact="cli" />
        <ProductVersion product="rostra" artifact="sdk" />
        <UpstreamCount source="rostra" metric="rules" />
        <RuleIndexTable source="rostra" locale="en" />
      </div>,
    );

    expect(screen.getAllByText('0.1.0')).toHaveLength(2);
    expect(screen.getByText('18')).toBeInTheDocument();
    expect(screen.getByRole('link', { name: 'rostra/geom/watertight-manifold' })).toHaveAttribute(
      'href',
      '/docs/rules/geom-and-spatial#watertight-manifold',
    );
    expect(
      screen.getByRole('link', { name: 'rostra/continuity/actor-identity-lock' }),
    ).toHaveAttribute('href', '/docs/rules/frame-and-continuity#actor-identity-lock');
  });

  it('expands custom MDX tags to Markdown while preserving fenced code blocks', () => {
    const sample = [
      '<Aside type="note" title="Pre-release">',
      'CLI <ProductVersion product="rostra" artifact="cli" /> ships <UpstreamCount source="rostra" metric="rules" /> rules.',
      '</Aside>',
      '',
      '<RuleIndexTable source="rostra" category="geom" locale="en" />',
      '',
      '```mdx',
      '<Aside type="note">literal inside fence</Aside>',
      '```',
    ].join('\n');

    const md = normalizeMdxToMarkdown(sample);

    expect(md).toContain('> **Pre-release:** CLI 0.1.0 ships 18 rules.');
    expect(md).toContain(
      '| [`rostra/geom/watertight-manifold`](/docs/rules/geom-and-spatial#watertight-manifold) |',
    );
    expect(md).toContain('<Aside type="note">literal inside fence</Aside>');
  });
});
