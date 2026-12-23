import { bootScale } from './ui/ui-scale';
import { hideBrowserMenu } from './ui/browser-menu';
import { startApp } from './app';
import { startLanguage, startPageTranslator } from './ui/i18n';

hideBrowserMenu();
bootScale();
void startLanguage().finally(() => { startApp(); startPageTranslator(); });
