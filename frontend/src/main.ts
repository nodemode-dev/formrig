import { bootScale } from './ui/ui-scale';
import { startApp } from './app';
import { startLanguage, startPageTranslator } from './ui/i18n';

bootScale();
void startLanguage().finally(() => { startApp(); startPageTranslator(); });
