import { useMemo, useState } from "react";
import logoUrl from "../assets/logo.jpg";
import type { RecentFileEntry, TabSummaryDto } from "../types/beeworks";

type WelcomeSection = "start" | "workspace" | "templates" | "shortcuts";

interface Props {
  recentFiles: RecentFileEntry[];
  tabs: TabSummaryDto[];
  activeTabId: number;
  onNewDocument: (bedW: number, bedH: number, name?: string) => void;
  onOpenProject: () => void;
  onOpenRecent: (path: string) => void;
  onTogglePinRecent: (path: string) => void;
  onRemoveRecent: (path: string) => void;
  onCreateTemplate: (templateId: string, bedW: number, bedH: number) => void;
  onSelectOpenTab: (id: number) => void;
  onContinueEditing: () => void;
}

const BED_PRESETS = [
  { label: "Laser 1300 × 900 mm (Padrão)", w: 1300, h: 900 },
  { label: "Laser 900 × 600 mm (Média)", w: 900, h: 600 },
  { label: "Laser 600 × 400 mm (Bancada)", w: 600, h: 400 },
  { label: "Prancha A4 (297 × 210 mm)", w: 297, h: 210 },
];

const LASER_TEMPLATES = [
  {
    id: "box_finger",
    title: "Caixa Encaixe Dedo (MDF 3 mm)",
    desc: "Base 100×70 mm e laterais pré-alinhadas para montagem por encaixe.",
    badge: "Corte + Marcação",
    w: 600,
    h: 400,
  },
  {
    id: "keychain",
    title: "Chaveiro Tag 55 × 35 mm",
    desc: "Contorno arredondado R8, furo de argola Ø5.2 mm e texto gravado.",
    badge: "Brinde / Acrílico",
    w: 600,
    h: 400,
  },
  {
    id: "power_matrix",
    title: "Matriz de Teste (Vel × Potência)",
    desc: "Grade 5×4 com variação automática de velocidade e potência por camada.",
    badge: "Calibração Material",
    w: 600,
    h: 400,
  },
  {
    id: "tech_plate",
    title: "Placa Técnica 200 × 120 mm",
    desc: "Chapa externa com 4 furos de fixação Ø5 mm e gravação de série.",
    badge: "Peça Técnica",
    w: 900,
    h: 600,
  },
];

function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 KB";
  if (bytes < 1024) return `${bytes} B`;
  const kb = bytes / 1024;
  if (kb < 1024) return `${kb.toFixed(1)} KB`;
  return `${(kb / 1024).toFixed(2)} MB`;
}

function formatDatePt(epochSecs: number): string {
  if (!epochSecs) return "Agora";
  const d = new Date(epochSecs * 1000);
  return d.toLocaleDateString("pt-BR", {
    day: "2-digit",
    month: "2-digit",
    year: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
  });
}

export function WelcomeView(props: Props) {
  const [section, setSection] = useState<WelcomeSection>("start");
  const [presetIdx, setPresetIdx] = useState(0);
  const [search, setSearch] = useState("");
  const chosenPreset = BED_PRESETS[presetIdx] ?? BED_PRESETS[0];

  const filteredRecents = useMemo(() => {
    const q = search.trim().toLowerCase();
    if (!q) return props.recentFiles;
    return props.recentFiles.filter(
      (r) => r.name.toLowerCase().includes(q) || r.path.toLowerCase().includes(q)
    );
  }, [props.recentFiles, search]);

  return (
    <div className="welcome-view">
      {/* Navegação lateral esquerda no padrão CorelDRAW */}
      <aside className="welcome-sidebar">
        <div className="welcome-brand">
          <img src={logoUrl} alt="BeeWorks" className="welcome-logo" />
          <div>
            <div className="welcome-brand-title">BeeWorks</div>
            <div className="welcome-brand-sub">Laser CAD / CAM Suite</div>
          </div>
        </div>

        <nav className="welcome-nav" aria-label="Seções da Tela Inicial">
          <button
            type="button"
            className={`welcome-nav-btn ${section === "start" ? "active" : ""}`}
            onClick={() => setSection("start")}
          >
            <span>Começar</span>
            <span className="welcome-nav-count">{props.recentFiles.length}</span>
          </button>
          <button
            type="button"
            className={`welcome-nav-btn ${section === "workspace" ? "active" : ""}`}
            onClick={() => setSection("workspace")}
          >
            <span>Área de Trabalho</span>
            <span className="welcome-nav-count">{props.tabs.length}</span>
          </button>
          <button
            type="button"
            className={`welcome-nav-btn ${section === "templates" ? "active" : ""}`}
            onClick={() => setSection("templates")}
          >
            <span>Modelos Laser</span>
            <span className="welcome-nav-count">{LASER_TEMPLATES.length}</span>
          </button>
          <button
            type="button"
            className={`welcome-nav-btn ${section === "shortcuts" ? "active" : ""}`}
            onClick={() => setSection("shortcuts")}
          >
            <span>Atalhos & Novidades</span>
          </button>
        </nav>

        <div className="welcome-side-actions">
          <button type="button" className="btn-gold" onClick={() => props.onNewDocument(chosenPreset.w, chosenPreset.h)}>
            + Novo documento
          </button>
          <button type="button" className="btn-secondary" onClick={props.onOpenProject}>
            Abrir documento...
          </button>
          <button
            type="button"
            className="btn-secondary"
            onClick={() => setSection("templates")}
          >
            Novo baseado em modelo...
          </button>
          {props.tabs.length > 0 && (
            <button
              type="button"
              className="btn-secondary"
              style={{ marginTop: 6, borderColor: "var(--accent-sky)", color: "var(--accent-sky)" }}
              onClick={props.onContinueEditing}
            >
              Voltar ao Canvas Ativo →
            </button>
          )}
        </div>
      </aside>

      {/* Painel principal direito */}
      <section className="welcome-main">
        {section === "start" && (
          <>
            <div className="welcome-header">
              <div>
                <h2>Começar no BeeWorks</h2>
                <p>Crie um projeto do zero, escolha a mesa da laser ou retome seus arquivos recentes `.bw`.</p>
              </div>
              <div className="welcome-header-controls">
                <label className="welcome-preset-label">
                  <span>Mesa padrão:</span>
                  <select
                    value={presetIdx}
                    onChange={(e) => setPresetIdx(Number(e.target.value))}
                  >
                    {BED_PRESETS.map((p, i) => (
                      <option key={p.label} value={i}>
                        {p.label}
                      </option>
                    ))}
                  </select>
                </label>
                <input
                  type="search"
                  className="welcome-search"
                  placeholder="Filtrar projetos recentes..."
                  value={search}
                  onChange={(e) => setSearch(e.target.value)}
                />
              </div>
            </div>

            <div className="welcome-grid-scroll">
              <div className="welcome-cards-grid">
                {/* Card fixo "+ Novo documento..." */}
                <button
                  type="button"
                  className="welcome-card welcome-card-new"
                  onClick={() => props.onNewDocument(chosenPreset.w, chosenPreset.h)}
                >
                  <div className="welcome-card-plus">+</div>
                  <div className="welcome-card-title">Novo documento...</div>
                  <div className="welcome-card-meta mono">
                    {chosenPreset.w} × {chosenPreset.h} mm
                  </div>
                </button>

                {/* Cards de arquivos recentes */}
                {filteredRecents.map((item) => (
                  <div
                    key={item.path}
                    className={`welcome-card ${item.pinned ? "pinned" : ""}`}
                    onClick={() => props.onOpenRecent(item.path)}
                    role="button"
                    tabIndex={0}
                    onKeyDown={(e) => {
                      if (e.key === "Enter") props.onOpenRecent(item.path);
                    }}
                    title={item.path}
                  >
                    <div className="welcome-card-actions" onClick={(e) => e.stopPropagation()}>
                      <button
                        type="button"
                        className={`welcome-icon-btn ${item.pinned ? "active" : ""}`}
                        title={item.pinned ? "Desafixar" : "Fixar no topo"}
                        onClick={() => props.onTogglePinRecent(item.path)}
                      >
                        ★
                      </button>
                      <button
                        type="button"
                        className="welcome-icon-btn"
                        title="Remover da lista"
                        onClick={() => props.onRemoveRecent(item.path)}
                      >
                        ×
                      </button>
                    </div>
                    <div
                      className="welcome-thumb"
                      dangerouslySetInnerHTML={{ __html: item.thumbnail_svg }}
                    />
                    <div className="welcome-card-footer">
                      <div className="welcome-card-title">{item.name}</div>
                      <div className="welcome-card-meta mono">
                        {item.bed_width_mm}×{item.bed_height_mm} mm · {formatBytes(item.file_size_bytes)}
                      </div>
                      <div className="welcome-card-path">{formatDatePt(item.last_opened_epoch)} · {item.path}</div>
                    </div>
                  </div>
                ))}
              </div>

              {filteredRecents.length === 0 && (
                <div className="welcome-empty-hint">
                  {props.recentFiles.length === 0
                    ? "Nenhum arquivo .bw salvo ainda. Use Salvar (Ctrl+S) ou clique em 'Abrir documento...' para começar seu histórico."
                    : "Nenhum projeto recente corresponde ao filtro digitado."}
                </div>
              )}
            </div>
          </>
        )}

        {section === "workspace" && (
          <>
            <div className="welcome-header">
              <div>
                <h2>Área de Trabalho e Abas Abertas</h2>
                <p>Alterne rapidamente entre os documentos abertos nesta sessão ou inicie uma nova aba.</p>
              </div>
              <button
                type="button"
                className="btn-gold"
                onClick={() => props.onNewDocument(chosenPreset.w, chosenPreset.h)}
              >
                + Nova Aba em Branco
              </button>
            </div>
            <div className="welcome-grid-scroll">
              <div className="welcome-list-grid">
                {props.tabs.map((t) => (
                  <div
                    key={t.id}
                    className={`welcome-row-card ${t.id === props.activeTabId ? "active" : ""}`}
                    onClick={() => props.onSelectOpenTab(t.id)}
                  >
                    <div>
                      <div className="welcome-card-title">
                        {t.name} {t.dirty ? "• Alterado" : ""}
                      </div>
                      <div className="welcome-card-meta">Aba #{t.id}</div>
                    </div>
                    <button type="button" className="btn-secondary">
                      Abrir Canvas →
                    </button>
                  </div>
                ))}
              </div>
            </div>
          </>
        )}

        {section === "templates" && (
          <>
            <div className="welcome-header">
              <div>
                <h2>Modelos Prontos para Corte & Gravação</h2>
                <p>Gere projetos parametrizados com camadas pré-configuradas para corte, gravação e calibração.</p>
              </div>
            </div>
            <div className="welcome-grid-scroll">
              <div className="welcome-templates-grid">
                {LASER_TEMPLATES.map((tpl) => (
                  <div key={tpl.id} className="welcome-template-card">
                    <div className="welcome-tpl-badge">{tpl.badge}</div>
                    <div className="welcome-card-title" style={{ fontSize: 14 }}>
                      {tpl.title}
                    </div>
                    <p className="welcome-tpl-desc">{tpl.desc}</p>
                    <div className="welcome-tpl-foot">
                      <span className="mono">{tpl.w} × {tpl.h} mm</span>
                      <button
                        type="button"
                        className="btn-gold"
                        onClick={() => props.onCreateTemplate(tpl.id, tpl.w, tpl.h)}
                      >
                        Usar Modelo
                      </button>
                    </div>
                  </div>
                ))}
              </div>
            </div>
          </>
        )}

        {section === "shortcuts" && (
          <>
            <div className="welcome-header">
              <div>
                <h2>Fluxo BeeWorks v0.1 — CorelDRAW + LaserSoft</h2>
                <p>Principais novidades e atalhos para desenhar e operar a máquina com agilidade.</p>
              </div>
            </div>
            <div className="welcome-grid-scroll">
              <div className="welcome-shortcuts-grid mono">
                <div className="stat-cell">Ctrl+N / Ctrl+O : Novo Documento / Abrir Explorer (.bw)</div>
                <div className="stat-cell">Ctrl+S / Ctrl+Shift+S : Salvar / Salvar Como (.bw)</div>
                <div className="stat-cell">Ctrl+I / Ctrl+E : Importar / Exportar 2 Etapas (EPS/AI/SVG/DXF/PLT/RD)</div>
                <div className="stat-cell">V / F10 (N) / B / F5 : Seleção / Edição Nós / Bézier / Mão Livre</div>
                <div className="stat-cell">F6 / F7 / Y / F8 / D : Retângulo / Elipse / Polígono / Texto / Cota Smart</div>
                <div className="stat-cell">Origem de Corte: Topo-Esquerdo do Objeto desenhado (padrão LaserSoft)</div>
                <div className="stat-cell">P / L / R / T / B / C / E : Alinhamentos rápidos CorelDRAW</div>
                <div className="stat-cell">Download ▾ : Enviar job compilado (PhSoft34) direto para a controladora</div>
              </div>
            </div>
          </>
        )}
      </section>
    </div>
  );
}
