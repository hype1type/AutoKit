import { createApp } from 'vue'
import { createPinia } from 'pinia'

import ElementPlus from 'element-plus'
import zhCn from 'element-plus/es/locale/lang/zh-cn'
import 'element-plus/dist/index.css'
// 深色主题的 CSS 变量（Element Plus 官方方案：给 <html> 挂 .dark）
import 'element-plus/theme-chalk/dark/css-vars.css'

import App from './App.vue'
import './styles/base.css'

const app = createApp(App)
app.use(createPinia())
// 组件库统一中文：日期选择、分页、弹窗按钮文案都是中文
app.use(ElementPlus, { locale: zhCn, size: 'small', zIndex: 3000 })
app.mount('#app')
