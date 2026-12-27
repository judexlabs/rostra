import '@testing-library/jest-dom/vitest';
import { cleanup, fireEvent, render, screen, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it } from 'vite-plus/test';
import { SHOWCASE_MANIFEST } from '@/data/showcase';
import { ShowcasePage } from './showcase-page';

describe('ShowcasePage', () => {
  afterEach(() => {
    cleanup();
  });

  beforeEach(() => {
    window.history.replaceState({}, '', '/showcase');
  });

  it('renders all 5 curated examples and filters by 2D, 3D, and Hybrid categories', () => {
    render(<ShowcasePage locale="en" />);

    expect(screen.getByRole('heading', { name: 'Interactive Showcase' })).toBeInTheDocument();
    const selector = screen.getByRole('region', { name: 'Select an example scene' });
    expect(within(selector).getAllByRole('button')).toHaveLength(5);

    fireEvent.click(screen.getByRole('button', { name: '2D (2)' }));
    expect(within(selector).getAllByRole('button')).toHaveLength(2);

    fireEvent.click(screen.getByRole('button', { name: '3D (2)' }));
    expect(within(selector).getAllByRole('button')).toHaveLength(2);

    fireEvent.click(screen.getByRole('button', { name: 'Hybrid (1)' }));
    expect(within(selector).getAllByRole('button')).toHaveLength(1);
  });

  it('renders Simplified Chinese copy cleanly on /zh-cn/showcase', () => {
    render(<ShowcasePage locale="zh-cn" />);

    expect(screen.getByRole('heading', { name: '交互成品展示' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: '全部 (5)' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Control Pack' })).toBeInTheDocument();
  });

  it('falls back to the first example for an unknown ?example= query param', () => {
    window.history.replaceState({}, '', '/showcase?example=does-not-exist');
    render(<ShowcasePage locale="en" />);

    expect(screen.getByRole('heading', { name: '2D Vector Puppet Explainer' })).toBeInTheDocument();
  });

  it('loads 3d-csg-turntable from query param and resets turntable mode when filtering to 2D', () => {
    window.history.replaceState({}, '', '/showcase?example=3d-csg-turntable');
    render(<ShowcasePage locale="en" />);

    expect(screen.getByRole('heading', { name: '3D CSG PBR Turntable' })).toBeInTheDocument();
    expect(screen.getByRole('link', { name: /Download \.glb/i })).toHaveAttribute(
      'href',
      '/showcase/3d-csg-turntable/model.glb',
    );

    const turntableBtn = screen.getByRole('button', { name: '360° Turntable' });
    fireEvent.click(turntableBtn);
    expect(screen.getByRole('slider', { name: 'Orbit turntable angle' })).toBeInTheDocument();

    fireEvent.click(screen.getByRole('button', { name: '2D (2)' }));
    expect(screen.getByRole('heading', { name: '2D Vector Puppet Explainer' })).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: '360° Turntable' })).not.toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Playback' })).toHaveAttribute(
      'aria-pressed',
      'true',
    );
  });

  it('scrubs Control Pack keyframes, drives keyboard split-wipe slider, and switches source tabs', () => {
    window.history.replaceState({}, '', '/showcase?example=hybrid-control-stage');
    render(<ShowcasePage locale="en" />);

    const hybrid = SHOWCASE_MANIFEST.examples.find((e) => e.slug === 'hybrid-control-stage');
    const hash0 = hybrid?.keyframes[0]?.blake3Hash ?? '';
    const hash1 = hybrid?.keyframes[1]?.blake3Hash ?? '';
    expect(hash0.length).toBeGreaterThan(16);
    expect(hash1).not.toBe(hash0);

    fireEvent.click(screen.getByRole('button', { name: 'Control Pack' }));
    expect(screen.getByText(/1 actor · \d+ visible kps/)).toBeInTheDocument();
    const blake3El = screen.getByTestId('telemetry-blake3');
    expect(blake3El).toHaveAttribute('title', hash0);

    fireEvent.change(screen.getByRole('slider', { name: 'Select sampled Control Pack keyframe' }), {
      target: { value: '1' },
    });
    expect(blake3El).toHaveAttribute('title', hash1);

    fireEvent.click(screen.getByRole('button', { name: 'Split Compare' }));
    const divider = screen.getByRole('slider', { name: 'Adjust split comparison divider' });
    expect(divider).toHaveAttribute('aria-valuenow', '50');
    fireEvent.keyDown(divider, { key: 'ArrowRight' });
    expect(divider).toHaveAttribute('aria-valuenow', '55');

    fireEvent.click(screen.getByRole('tab', { name: 'Scene IR JSON' }));
    expect(screen.getByText('examples/hybrid-control-stage/rostra.scene.json')).toBeInTheDocument();

    fireEvent.click(screen.getByRole('tab', { name: 'TypeScript SDK' }));
    expect(screen.getByText('examples/hybrid-control-stage/scene.ts')).toBeInTheDocument();

    fireEvent.click(screen.getByRole('tab', { name: 'Run Locally' }));
    expect(
      screen.getByText('rostra check examples/hybrid-control-stage/rostra.scene.json'),
    ).toBeInTheDocument();
  });
});
