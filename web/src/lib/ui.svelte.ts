/** Toolbar/page state, so a single AppBar in the layout can be driven by routes. */

export interface UiTab {
  id: string;
  icon: string;
  label: string;
}

export const ui = $state({
  title: "",
  subtitle: "",
  tabs: [] as UiTab[],
  activeTab: 0,
  showBack: false,
  showMenu: true,
  showSearch: true,
  showIncognito: false,
  searchValue: "",
  onBack: null as (() => void) | null,
  onTab: null as ((id: string, index: number) => void) | null,
  onSearchSubmit: null as ((q: string) => void) | null,
  elevated: false,
});

export function resetUi(): void {
  ui.title = "";
  ui.subtitle = "";
  ui.tabs = [];
  ui.activeTab = 0;
  ui.showBack = false;
  ui.showMenu = true;
  ui.showSearch = true;
  ui.showIncognito = false;
  ui.searchValue = "";
  ui.onBack = null;
  ui.onTab = null;
  ui.onSearchSubmit = null;
}
