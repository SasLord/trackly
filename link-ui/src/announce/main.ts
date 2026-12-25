import '@trackly/design/global.scss';
import '@trackly/link-design/global.scss';
import { mount } from 'svelte';
import AnnounceApp from './AnnounceApp.svelte';

const target = document.getElementById('app');
if (!target) {
  throw new Error('Элемент #app не найден в announce.html');
}

const app = mount(AnnounceApp, { target });

export default app;
