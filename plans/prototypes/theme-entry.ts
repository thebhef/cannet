// Prototype entry for themes.html: exposes the app's real theme module
// (canvas colors + wheels), its icon registry, and the stylesheet's text
// (used only to derive forced :hover/:focus previews when the browser
// refuses to read the linked sheet's rules over file://). Nothing here
// decides a color.
import { THEMES } from "../../apps/gui/src/theme";
import { ICON_REGISTRY } from "../../apps/gui/src/Icon";
import indexCss from "../../apps/gui/src/index.css";

declare global {
  interface Window {
    CANNET_THEMES: typeof THEMES;
    CANNET_ICONS: typeof ICON_REGISTRY;
    CANNET_INDEX_CSS: string;
  }
}

window.CANNET_THEMES = THEMES;
window.CANNET_ICONS = ICON_REGISTRY;
window.CANNET_INDEX_CSS = indexCss;
