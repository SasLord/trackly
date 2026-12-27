import { fileURLToPath } from 'node:url';
import { defineConfig } from 'vite';

// Страница пробы avatar_webview_probe. В сборку Link не входит: каталог вывода задаёт
// scripts/probe-avatar-webview.mjs (временный, вне репозитория).
export default defineConfig({
  root: fileURLToPath(new URL('.', import.meta.url)),
  logLevel: 'warn',
  build: { emptyOutDir: true },
});
