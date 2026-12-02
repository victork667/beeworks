import type { TabSummaryDto } from "../types/beeworks";

interface Props {
  tabs: TabSummaryDto[];
  activeTabId: number;
  onSelectTab: (id: number) => void;
  onCloseTab: (id: number) => void;
  onNewTab: () => void;
}

export function DocumentTabs({
  tabs,
  activeTabId,
  onSelectTab,
  onCloseTab,
  onNewTab,
}: Props) {
  return (
    <div className="doc-tabs-bar" role="tablist" aria-label="Documentos abertos">
      {tabs.map((tab) => {
        const active = tab.id === activeTabId;
        return (
          <div
            key={tab.id}
            role="tab"
            aria-selected={active}
            className={`doc-tab ${active ? "active" : ""}`}
            onClick={() => onSelectTab(tab.id)}
          >
            <span>
              {tab.name}
              {tab.dirty ? "*" : ""}
            </span>
            <button
              type="button"
              className="doc-tab-close"
              title="Fechar aba"
              onClick={(e) => {
                e.stopPropagation();
                onCloseTab(tab.id);
              }}
            >
              ×
            </button>
          </div>
        );
      })}
      <button type="button" className="doc-tab-add" title="Nova aba (Ctrl+N)" onClick={onNewTab}>
        +
      </button>
    </div>
  );
}
