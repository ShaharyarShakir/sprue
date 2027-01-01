// @ts-check
import starlight from '@astrojs/starlight';
import { defineConfig } from 'astro/config';

export default defineConfig({
  site: 'https://shaharyarshakir.github.io',
  base: '/sprue',
  // The logo and screenshots live outside site/.
  vite: { server: { fs: { allow: ['..'] } } },
  integrations: [
    starlight({
      title: 'Sprue',
      description: 'Build your own installer ISO from one TOML file.',
      logo: { src: '../assets/sprue.svg' },
      favicon: '/favicon.svg',
      social: [
        { icon: 'github', label: 'GitHub', href: 'https://github.com/ShaharyarShakir/sprue' },
      ],
      customCss: ['./src/styles/sprue.css'],
      // The app has one dark theme, so the site does too.
      components: {
        ThemeProvider: './src/components/ThemeProvider.astro',
        ThemeSelect: './src/components/ThemeSelect.astro',
      },
      expressiveCode: { themes: ['github-dark'] },
      sidebar: [
        { label: 'Start', items: ['getting-started', 'config'] },
        { label: 'Using Sprue', items: ['desktop-app', 'installing', 'testing'] },
        { label: 'Project', items: ['architecture', 'status'] },
      ],
    }),
  ],
});
