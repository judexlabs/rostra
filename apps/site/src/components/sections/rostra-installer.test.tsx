import '@testing-library/jest-dom/vitest';
import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vite-plus/test';
import { RostraInstaller } from './rostra-installer';

describe('RostraInstaller', () => {
  it('switches between source, MCP, local SDK, and release preview tabs', () => {
    render(<RostraInstaller locale="en" />);

    expect(screen.getByText(/cargo install --path crates\/rostra-cli/)).toBeInTheDocument();

    fireEvent.click(screen.getByRole('tab', { name: 'MCP Server' }));
    expect(screen.getByText(/rostra mcp --workspace/)).toBeInTheDocument();

    fireEvent.click(screen.getByRole('tab', { name: 'TS SDK (Local)' }));
    expect(screen.getByText(/pnpm sdk:test/)).toBeInTheDocument();

    fireEvent.click(screen.getByRole('tab', { name: 'install.sh (Preview)' }));
    expect(screen.getByText(/scripts\/install\.sh --dry-run/)).toBeInTheDocument();
  });
});
