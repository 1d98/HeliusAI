import path from 'node:path';

import react from '@vitejs/plugin-react';
import { defineConfig } from 'vitest/config';

export default defineConfig({
  plugins: [react()],
  resolve: {
    alias: {
      '@': path.resolve(__dirname, 'src'),
    },
  },
  test: {
    globals: true,
    environment: 'jsdom',
    setupFiles: ['./src/test/setup.ts'],
    css: true,
    coverage: {
      provider: 'v8',
      reporter: ['text', 'html'],
      include: ['src/**/*.{ts,tsx}'],
      exclude: [
        'src/**/*.{test,spec}.{ts,tsx}',
        'src/test/**',
        'src/main.tsx',
        'src/**/index.ts',
        'src-tauri/**',
        'src/generated/**',
      ],
    },
    exclude: [
      'node_modules',
      'dist',
      'src-tauri/**',
      'tests/e2e/**',
      '**/*.spec.ts',
      '**/*.e2e.test.ts',
    ],
  },
});
