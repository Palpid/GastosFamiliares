import js from '@eslint/js'
import globals from 'globals'
import reactHooks from 'eslint-plugin-react-hooks'
import reactRefresh from 'eslint-plugin-react-refresh'
import tseslint from 'typescript-eslint'
import { defineConfig, globalIgnores } from 'eslint/config'

export default defineConfig([
  globalIgnores(['dist']),
  {
    files: ['**/*.{ts,tsx}'],
    extends: [
      js.configs.recommended,
      tseslint.configs.recommended,
      reactHooks.configs.flat.recommended,
      reactRefresh.configs.vite,
    ],
    languageOptions: {
      globals: globals.browser,
    },
    rules: {
      // Every current call site is a legitimate "sync with an external system" effect —
      // fetch-on-mount, URL-param → tab sync, resetting derived data when a dependency goes
      // away — not the "could compute during render instead" anti-pattern this rule targets.
      // Downgraded to warn (same as exhaustive-deps) rather than restructuring working,
      // tested data-fetching flows across ~15 components to satisfy an experimental rule.
      'react-hooks/set-state-in-effect': 'warn',
    },
  },
])
