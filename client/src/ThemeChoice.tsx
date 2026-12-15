// The read-only flow server has no Settings view, so it keeps this choice in its bar.
import { Switch } from './parts';
import { type Theme, useTheme } from './theme';
import { APP_WORDS } from './words';

export function ThemeChoice() {
  const [theme, setTheme] = useTheme();
  return (
    <Switch<Theme>
      label={APP_WORDS.lightOrDark}
      value={theme}
      onChange={setTheme}
      choices={[
        { value: 'auto', name: APP_WORDS.auto, title: APP_WORDS.autoTitle },
        { value: 'light', name: APP_WORDS.light },
        { value: 'dark', name: APP_WORDS.dark },
      ]}
    />
  );
}
