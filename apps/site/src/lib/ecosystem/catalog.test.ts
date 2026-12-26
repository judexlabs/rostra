import { describe, expect, it } from 'vite-plus/test';
import {
  resolveEcosystemHref,
  resolveOrgHomeHref,
  STATIC_ECOSYSTEM_CATALOG,
  validateEcosystemCatalog,
} from './catalog.ts';

describe('ecosystem catalog', () => {
  it('contains the canonical 7-product catalog with rostra live at rostra.judexlabs.com', () => {
    expect(STATIC_ECOSYSTEM_CATALOG.items.map((item) => item.id)).toEqual([
      'docket',
      'remand',
      'inquest',
      'rubric',
      'miter',
      'assize',
      'rostra',
    ]);

    const rostra = STATIC_ECOSYSTEM_CATALOG.items.find((item) => item.id === 'rostra');
    expect(rostra).toBeDefined();
    expect(rostra?.status).toBe('live');
    expect(rostra?.href).toBe('https://rostra.judexlabs.com');
    expect(rostra?.supportsLocalePrefix).toBe(true);
    expect(rostra?.docsHref).toBe('https://rostra.judexlabs.com/docs');
    expect(rostra && resolveEcosystemHref(rostra, 'en')).toBe('https://rostra.judexlabs.com');
    expect(rostra && resolveEcosystemHref(rostra, 'zh-cn')).toBe(
      'https://rostra.judexlabs.com/zh-cn',
    );
    expect(resolveOrgHomeHref(STATIC_ECOSYSTEM_CATALOG, 'en')).toBe('https://judexlabs.com');
    expect(resolveOrgHomeHref(STATIC_ECOSYSTEM_CATALOG, 'zh-cn')).toBe(
      'https://judexlabs.com/zh-cn',
    );
  });

  it('validates allowed HTTPS URLs and rejects untrusted hosts', () => {
    expect(validateEcosystemCatalog(STATIC_ECOSYSTEM_CATALOG)).not.toBeNull();
    const tampered = {
      ...STATIC_ECOSYSTEM_CATALOG,
      items: STATIC_ECOSYSTEM_CATALOG.items.map((item) =>
        item.id === 'rostra' ? { ...item, href: 'https://attacker.example/rostra' } : item,
      ),
    };
    expect(validateEcosystemCatalog(tampered)).toBeNull();
  });
});
