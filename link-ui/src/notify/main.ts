import '@trackly/design/global.scss';
import '@trackly/link-design/global.scss';
import { mount } from 'svelte';
import NotifyApp from './NotifyApp.svelte';

// Тема приходит событием link-notify-state, initTheme здесь не нужен.
const target = document.getElementById('app');
if (!target) {
  throw new Error('Элемент #app не найден в notify.html');
}

const app = mount(NotifyApp, { target });

export default app;
