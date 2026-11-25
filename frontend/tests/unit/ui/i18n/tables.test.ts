import { describe } from 'vitest';
import { fi } from '@src/ui/i18n/fi';
import { fr } from '@src/ui/i18n/fr';
import { hi } from '@src/ui/i18n/hi';
import { hu } from '@src/ui/i18n/hu';
import { id } from '@src/ui/i18n/id';
import { it as itTable } from '@src/ui/i18n/it';
import { ja } from '@src/ui/i18n/ja';
import { ko } from '@src/ui/i18n/ko';
import { nb } from '@src/ui/i18n/nb';
import { tableInvariants } from '../../_support/RF02';

describe('full translation tables', () => {
  tableInvariants('fi', fi, fr, { maxUntranslated: 0.1 });
  tableInvariants('fr', fr, fi, { maxUntranslated: 0.1 });
  tableInvariants('hu', hu, fi, { maxUntranslated: 0.1 });
  tableInvariants('id', id, fi, { maxUntranslated: 0.1 });
  tableInvariants('it', itTable, fi, { maxUntranslated: 0.1 });
  tableInvariants('nb', nb, fi, { maxUntranslated: 0.1 });
  tableInvariants('hi', hi, fi, { maxUntranslated: 0.05, script: /[\u0900-\u097f]/ });
  tableInvariants('ja', ja, fi, { maxUntranslated: 0.05, script: /[\u3040-\u30ff\u4e00-\u9fff]/ });
  tableInvariants('ko', ko, fi, { maxUntranslated: 0.05, script: /[\uac00-\ud7af]/ });
});
