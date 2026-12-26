import '@testing-library/jest-dom/vitest';
import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { describe, expect, it } from 'vite-plus/test';
import { SearchDialog, type PagefindModule } from './search-dialog';

describe('SearchDialog', () => {
  it('filters Pagefind results by active locale and navigates to safe internal docs URL', async () => {
    let navigatedTo: string | null = null;
    const fakePagefind: PagefindModule = {
      search: async () => ({
        results: [
          {
            id: 'en-1',
            data: async () => ({
              url: '/docs/scene-ir',
              meta: { title: 'Scene IR v1 & Profiles', section: 'Docs' },
              excerpt: 'Declarative <mark>Scene IR</mark> v1',
            }),
          },
          {
            id: 'zh-1',
            data: async () => ({
              url: '/zh-cn/docs/scene-ir',
              meta: { title: 'Scene IR v1 与交付配置', section: 'Docs' },
              excerpt: '声明式 <mark>Scene IR</mark>',
            }),
          },
        ],
      }),
    };

    const loadFake = async () => fakePagefind;

    render(
      <SearchDialog
        open
        onOpenChange={() => undefined}
        locale="en"
        loadPagefind={loadFake}
        onNavigate={(url) => {
          navigatedTo = url;
        }}
      />,
    );

    const input = screen.getByRole('combobox');
    fireEvent.change(input, { target: { value: 'Scene IR' } });

    await waitFor(() => {
      expect(screen.getByText('Scene IR v1 & Profiles')).toBeInTheDocument();
    });
    expect(screen.queryByText('Scene IR v1 与交付配置')).not.toBeInTheDocument();

    fireEvent.click(screen.getByText('Scene IR v1 & Profiles'));
    expect(navigatedTo).toBe('/docs/scene-ir');
  });
});
