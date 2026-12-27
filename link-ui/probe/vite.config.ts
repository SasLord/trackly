import process from 'node:process';
import { fileURLToPath } from 'node:url';
import { svelte, vitePreprocess } from '@sveltejs/vite-plugin-svelte';
import { defineConfig, type Plugin } from 'vite';

// Страница пробы avatar_webview_probe. В сборку Link не входит: каталог вывода задаёт
// scripts/probe-avatar-webview.mjs (временный, вне репозитория).

// Мутация исходника на лету, файл в репозитории не меняется: фото поворачивается против часовой.
const CW = 'ctx.rotate((rotation * Math.PI) / 180);';
const counterClockwise: Plugin = {
  name: 'probe-mutate-rotate',
  enforce: 'pre',
  transform(code, id) {
    if (!id.endsWith('/AvatarCropper.svelte')) return null;
    if (code.split(CW).length !== 2) throw new Error(`якорь мутации не найден: ${CW}`);
    return code.replace(CW, CW.replace('(rotation', '(-rotation'));
  },
};

export default defineConfig({
  root: fileURLToPath(new URL('.', import.meta.url)),
  logLevel: 'warn',
  plugins: [
    ...(process.env.PROBE_MUTATE === 'rotate' ? [counterClockwise] : []),
    svelte({ configFile: false, preprocess: vitePreprocess() }),
  ],
  build: { emptyOutDir: true },
});
