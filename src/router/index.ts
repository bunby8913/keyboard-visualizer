import { createRouter, createWebHashHistory } from 'vue-router'

export const router = createRouter({
  history: createWebHashHistory(),
  routes: [
    {
      path: '/',
      name: 'Live',
      component: () => import('../views/LiveView.vue'),
    },
    {
      path: '/configure',
      name: 'Configure',
      component: () => import('../views/ConfigureView.vue'),
    },
    {
      path: '/hud',
      name: 'Hud',
      component: () => import('../views/HudView.vue'),
      meta: { bare: true },
    },
    {
      path: '/:pathMatch(.*)*',
      redirect: '/',
    },
  ],
})
