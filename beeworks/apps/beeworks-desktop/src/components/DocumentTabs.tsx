import type { TabSummaryDto } from "../types/beeworks";

interface Props {
  tabs: TabSummaryDto[];
  activeTabId: number;
  showWelcome: boolean;
  onOpenWelcome: () => void;
  onSelectTab: (id: number) => void;
  onCloseTab: (id: number) => void;
  onNewTab: () => void;
}

export function DocumentTabs({
  tabs,
  activeTabId,
  showWelcome,
  onOpenWelcome,
  onSelectTab,
  onCloseTab,
  onNewTab,
}: Props) {
  return (
    <div className="doc-tabs-bar" role="tablist" aria-label="Documentos abertos">
      <button
        type="button"
        role="tab"
        aria-selected={showWelcome}
        className={`doc-tab doc-tab-home ${showWelcome ? "active" : ""}`}
        onClick={onOpenWelcome}
        title="Tela Inicial BeeWorks (Arquivos Recentes e Modelos)"
      >
        <svg width="13" height="13" viewBox="0 0 16 16" fill="none" aria-hidden="true">
          <path
            d="M2.2 7.2L8 2.4L13.8 7.2V13.6H9.8V9.6H6.2V13.6H2.2V7.2Z"
            stroke="currentColor"
            strokeWidth="1.4"
            strokeLinejoin="round"
          />
        </svg>
        <span>Início</span>
      </button>

      {tabs.map((t) => {
        const active = !showWelcome && t.id === activeTabId;
        return (
          <div
            key={t.id}
            role="tab"
            aria-selected={active}
            className={`doc-tab ${active ? "active" : ""}`}
            onClick={() => onSelectTab(t.id)}
            title={t.name}
          >
            <span className="doc-tab-dot" />
            <span className="doc-tab-title">
              {t.name}
              {t.dirty ? <span className="doc-tab-dirty" title="Alterações não salvas"> *</span> : null}
            </span>
            <button
              type="button"
              className="doc-tab-close"
              title="Fechar aba"
              onClick={(e) => {
                e.stopPropagation();
                onCloseTab(t.id);
              }}
            >
              ×
            </button>
          </div>
        );
      })}
      <button
        type="button"
        className="doc-tab-new"
        title="Novo documento (Ctrl+N)"
        onClick={onNewTab}
      >
        +
      </button>
    </div>
  );
}
