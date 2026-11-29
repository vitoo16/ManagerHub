import { i18n } from './index';

import vi from './set-piece-vi';

let registered = false;
export function registerSetPieceI18n(): void {
  if (registered) return;
  registered = true;
  i18n.addResourceBundle('vi', 'translation', vi, true, false);
  i18n.addResourceBundle('en', 'translation', Object.fromEntries(Object.keys(vi).map(key => [key, key])), true, false);
}
