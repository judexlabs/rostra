import { resolveProductVersion } from '@/lib/upstream-markdown';

export interface ProductVersionProps {
  readonly product: 'rostra';
  readonly artifact?: 'cli' | 'sdk';
}

export function ProductVersion({ product, artifact }: ProductVersionProps) {
  return <span className="font-mono tabular-nums">{resolveProductVersion(product, artifact)}</span>;
}
