import '@testing-library/jest-dom/vitest';
import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vite-plus/test';
import { STATIC_ECOSYSTEM_CATALOG } from '@/lib/ecosystem/catalog';
import { EcosystemCatalogContext, EcosystemSwitcher } from './ecosystem-switcher';

describe('EcosystemSwitcher', () => {
  it('renders the 7-product matrix with Rostra marked current and live', () => {
    render(
      <EcosystemCatalogContext.Provider value={STATIC_ECOSYSTEM_CATALOG}>
        <EcosystemSwitcher currentProductId="rostra" locale="en" hrefOverrides={{ rostra: '/' }} />
      </EcosystemCatalogContext.Provider>,
    );

    fireEvent.click(screen.getByRole('button', { name: /Products/i }));

    const rostraLink = screen.getByRole('link', { name: /Rostra/i });
    expect(rostraLink).toHaveAttribute('href', '/');
    expect(rostraLink).toHaveAttribute('aria-current', 'page');

    const remandLink = screen.getByRole('link', { name: /Remand/i });
    expect(remandLink).toHaveAttribute('href', 'https://remand.judexlabs.com');

    const miterLink = screen.getByRole('link', { name: /Miter/i });
    expect(miterLink).toHaveTextContent('In Dev');
  });
});
