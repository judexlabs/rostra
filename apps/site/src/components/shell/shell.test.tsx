import '@testing-library/jest-dom/vitest';
import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vite-plus/test';
import { SiteFooter } from './site-footer';
import { SiteHeader } from './site-header';
import { ThemeProvider } from './theme-provider';

describe('SiteHeader and SiteFooter', () => {
  it('renders bilingual header navigation, search trigger, and footer links without api/versions', () => {
    render(
      <ThemeProvider>
        <SiteHeader locale="en" pathname="/" />
        <SiteFooter locale="en" />
      </ThemeProvider>,
    );

    expect(screen.getByRole('button', { name: /Search documentation/i })).toBeInTheDocument();
    const showcaseLinks = screen.getAllByRole('link', { name: 'Showcase' });
    expect(showcaseLinks).toHaveLength(2);
    for (const link of showcaseLinks) {
      expect(link).toHaveAttribute('href', '/showcase');
    }
    const docsLinks = screen.getAllByRole('link', { name: 'Docs' });
    expect(docsLinks).toHaveLength(2);
    for (const link of docsLinks) {
      expect(link).toHaveAttribute('href', '/docs');
    }
    expect(screen.getByRole('link', { name: 'llms.txt' })).toHaveAttribute('href', '/llms.txt');
    expect(screen.queryByText(/api\/versions/)).not.toBeInTheDocument();
  });
});
