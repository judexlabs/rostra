import '@testing-library/jest-dom/vitest';
import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vite-plus/test';
import { RostraInstaller } from './rostra-installer';

describe('RostraInstaller', () => {
  it('switches between install.sh, Cargo, TS SDK, and MCP Server tabs', () => {
    render(<RostraInstaller locale="en" />);

    expect(screen.getByText(/releases\/latest\/download\/install\.sh \| sh/)).toBeInTheDocument();

    fireEvent.click(screen.getByRole('tab', { name: 'Cargo' }));
    expect(screen.getByText(/cargo install rostra-cli/)).toBeInTheDocument();

    fireEvent.click(screen.getByRole('tab', { name: 'TS SDK' }));
    expect(screen.getByText(/pnpm add @judexlabs\/rostra/)).toBeInTheDocument();

    fireEvent.click(screen.getByRole('tab', { name: 'MCP Server' }));
    expect(screen.getByText(/rostra mcp --workspace/)).toBeInTheDocument();
  });
});
