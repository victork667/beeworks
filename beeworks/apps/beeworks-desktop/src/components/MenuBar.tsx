import { useEffect, useRef, useState } from "react";
import logoUrl from "../assets/logo.jpg";
import { IconBeeHex, IconHoneycombCluster } from "./Icons";
import type { AlignOp, BooleanOp } from "../types/beeworks";

interface Props {
  selectedCount: number;
  canUndo: boolean;
  canRedo: boolean;
  hasClipboard: boolean;
  hasGuides: boolean;
  docName: string;
  rightDockCollapsed: boolean;
  showDimensions: boolean;
  onNewTab: () => void;
  onOpenWelcome: () => void;
  onOpenBw: () => void;
  onSaveBw: () => void;
  onSaveBwAs: () => void;
  onImportClick: () => void;
  onExportSvg: () => void;
  onToggleRightDock: () => void;
  onToggleDimensions: () => void;
  onUndo: () => void;
  onRedo: () => void;
  onCopy: () => void;
  onPaste: () => void;
  onDuplicate: () => void;
  onDelete: () => void;
  onSelectAll: () => void;
  onToggleRulers: () => void;
  onToggleGrid: () => void;
  onToggleGuides: () => void;
  onClearGuides: () => void;
  onFitBed: () => void;
  onZoomSelection: () => void;
  onAlign: (op: AlignOp) => void;
  onBoolean: (op: BooleanOp) => void;
  onGroup: () => void;
  onUngroup: () => void;
  onCombine: () => void;
  onBreakApart: () => void;
  onConvertToCurves: () => void;
  onMirror: (horizontal: boolean) => void;
  onOffset: (deltaMm: number) => void;
  onRunCam: () => void;
  onAutoFix: () => void;
  onCompilePhSoft: () => void;
  onOpenMachineModal: () => void;
  onShowShortcuts: () => void;
  onToggleConstruction?: () => void;
  onOpenSketchModal?: () => void;
  onSelectDimensionTool?: () => void;
  onAutoBoundary?: () => void;
  onOpenArrayModal?: (tab: "rect" | "circular" | "offset") => void;
}

type MenuKey = "file" | "edit" | "view" | "object" | "cam" | "machine" | "help";

export function MenuBar(props: Props) {
  const [openMenu, setOpenMenu] = useState<MenuKey | null>(null);
  const wrapRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    const onDocDown = (e: MouseEvent) => {
      if (wrapRef.current && !wrapRef.current.contains(e.target as Node)) {
        setOpenMenu(null);
      }
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setOpenMenu(null);
    };
    window.addEventListener("mousedown", onDocDown);
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("mousedown", onDocDown);
      window.removeEventListener("keydown", onKey);
    };
  }, []);

  const act = (fn: () => void) => {
    setOpenMenu(null);
    fn();
  };

  return (
    <div className="menu-bar" ref={wrapRef}>
      <div className="menu-bar-left">
        <div className="menu-brand-mini">
          <img src={logoUrl} alt="BeeWorks" />
          <span>
            Bee<b>Works</b>
          </span>
        </div>

        {(
          [
            ["file", "Arquivo"],
            ["edit", "Editar"],
            ["view", "Exibir"],
            ["object", "Objeto"],
            ["cam", "Processo/CAM"],
            ["machine", "Máquina"],
            ["help", "Ajuda"],
          ] as Array<[MenuKey, string]>
        ).map(([key, label]) => (
          <div key={key} className="menu-trigger-wrap">
            <button
              type="button"
              className={`menu-trigger ${openMenu === key ? "open" : ""}`}
              onClick={() => setOpenMenu((cur) => (cur === key ? null : key))}
              onMouseEnter={() => {
                if (openMenu && openMenu !== key) setOpenMenu(key);
              }}
            >
              {label}
            </button>

            {openMenu === key && key === "file" && (
              <div className="menu-dropdown">
                <button type="button" className="menu-item" onClick={() => act(props.onNewTab)}>
                  <span>Nova Aba / Documento</span>
                  <span className="menu-kbd">Ctrl+N</span>
                </button>
                <button type="button" className="menu-item" onClick={() => act(props.onOpenWelcome)}>
                  <span>Tela Inicial (Recentes & Modelos)</span>
                  <span className="menu-kbd">Início</span>
                </button>
                <button type="button" className="menu-item" onClick={() => act(props.onOpenBw)}>
                  <span>Abrir Projeto (.bw)...</span>
                  <span className="menu-kbd">Ctrl+O</span>
                </button>
                <button type="button" className="menu-item" onClick={() => act(props.onSaveBw)}>
                  <span>Salvar Projeto (.bw)</span>
                  <span className="menu-kbd">Ctrl+S</span>
                </button>
                <button type="button" className="menu-item" onClick={() => act(props.onSaveBwAs)}>
                  <span>Salvar Como (.bw)...</span>
                  <span className="menu-kbd">Ctrl+Shift+S</span>
                </button>
                <div className="menu-divider" />
                <button type="button" className="menu-item" onClick={() => act(props.onImportClick)}>
                  <span>Importar Vetor / Imagem...</span>
                  <span className="menu-kbd">Ctrl+I</span>
                </button>
                <button type="button" className="menu-item" onClick={() => act(props.onExportSvg)}>
                  <span>Exportar Multi-Formato (SVG/DXF/PLT/PDF/RD)...</span>
                  <span className="menu-kbd">Ctrl+E</span>
                </button>
              </div>
            )}

            {openMenu === key && key === "edit" && (
              <div className="menu-dropdown">
                <button type="button" className="menu-item" disabled={!props.canUndo} onClick={() => act(props.onUndo)}>
                  <span>Desfazer</span>
                  <span className="menu-kbd">Ctrl+Z</span>
                </button>
                <button type="button" className="menu-item" disabled={!props.canRedo} onClick={() => act(props.onRedo)}>
                  <span>Refazer</span>
                  <span className="menu-kbd">Ctrl+Y</span>
                </button>
                <div className="menu-divider" />
                <button type="button" className="menu-item" disabled={props.selectedCount < 1} onClick={() => act(props.onCopy)}>
                  <span>Copiar</span>
                  <span className="menu-kbd">Ctrl+C</span>
                </button>
                <button type="button" className="menu-item" disabled={!props.hasClipboard} onClick={() => act(props.onPaste)}>
                  <span>Colar</span>
                  <span className="menu-kbd">Ctrl+V</span>
                </button>
                <button type="button" className="menu-item" disabled={props.selectedCount < 1} onClick={() => act(props.onDuplicate)}>
                  <span>Duplicar</span>
                  <span className="menu-kbd">Ctrl+D</span>
                </button>
                <div className="menu-divider" />
                <button type="button" className="menu-item" onClick={() => act(props.onSelectAll)}>
                  <span>Selecionar Tudo</span>
                  <span className="menu-kbd">Ctrl+A</span>
                </button>
                <button type="button" className="menu-item" disabled={props.selectedCount < 1} onClick={() => act(props.onDelete)}>
                  <span>Excluir</span>
                  <span className="menu-kbd">Del</span>
                </button>
              </div>
            )}

            {openMenu === key && key === "view" && (
              <div className="menu-dropdown">
                <button type="button" className="menu-item" onClick={() => act(props.onFitBed)}>
                  <span>Enquadrar Toda a Mesa</span>
                  <span className="menu-kbd">F4</span>
                </button>
                <button type="button" className="menu-item" disabled={props.selectedCount < 1} onClick={() => act(props.onZoomSelection)}>
                  <span>Zoom na Seleção</span>
                  <span className="menu-kbd">Shift+F2</span>
                </button>
                <div className="menu-divider" />
                <button type="button" className="menu-item" onClick={() => act(props.onToggleRulers)}>
                  <span>Alternar Réguas</span>
                  <span className="menu-kbd" />
                </button>
                <button type="button" className="menu-item" onClick={() => act(props.onToggleGrid)}>
                  <span>Alternar Grade</span>
                  <span className="menu-kbd" />
                </button>
                <button type="button" className="menu-item" onClick={() => act(props.onToggleGuides)}>
                  <span>Alternar Linhas-Guia</span>
                  <span className="menu-kbd" />
                </button>
                <button type="button" className="menu-item" onClick={() => act(props.onToggleDimensions)}>
                  <span>{props.showDimensions ? "✓ Mostrar Cotas Técnicas" : "Mostrar Cotas Técnicas"}</span>
                  <span className="menu-kbd" />
                </button>
                <button type="button" className="menu-item" onClick={() => act(props.onToggleRightDock)}>
                  <span>{props.rightDockCollapsed ? "Expandir Painel Laser / Camadas" : "✓ Recolher Painel Laser / Camadas"}</span>
                  <span className="menu-kbd">F9</span>
                </button>
                <button type="button" className="menu-item" disabled={!props.hasGuides} onClick={() => act(props.onClearGuides)}>
                  <span>Limpar Linhas-Guia</span>
                  <span className="menu-kbd" />
                </button>
              </div>
            )}

            {openMenu === key && key === "object" && (
              <div className="menu-dropdown">
                <button type="button" className="menu-item" disabled={props.selectedCount < 1} onClick={() => act(() => props.onAlign("center_on_bed"))}>
                  <span>Centralizar na Página</span>
                  <span className="menu-kbd">P</span>
                </button>
                <button type="button" className="menu-item" disabled={props.selectedCount < 2} onClick={() => act(() => props.onAlign("left"))}>
                  <span>Alinhar à Esquerda</span>
                  <span className="menu-kbd">L</span>
                </button>
                <button type="button" className="menu-item" disabled={props.selectedCount < 2} onClick={() => act(() => props.onAlign("right"))}>
                  <span>Alinhar à Direita</span>
                  <span className="menu-kbd">R</span>
                </button>
                <button type="button" className="menu-item" disabled={props.selectedCount < 2} onClick={() => act(() => props.onAlign("top"))}>
                  <span>Alinhar ao Topo</span>
                  <span className="menu-kbd">T</span>
                </button>
                <button type="button" className="menu-item" disabled={props.selectedCount < 2} onClick={() => act(() => props.onAlign("bottom"))}>
                  <span>Alinhar à Base</span>
                  <span className="menu-kbd">B</span>
                </button>
                <div className="menu-divider" />
                <button type="button" className="menu-item" disabled={props.selectedCount < 2} onClick={() => act(props.onGroup)}>
                  <span>Agrupar</span>
                  <span className="menu-kbd">Ctrl+G</span>
                </button>
                <button type="button" className="menu-item" disabled={props.selectedCount < 1} onClick={() => act(props.onUngroup)}>
                  <span>Desagrupar</span>
                  <span className="menu-kbd">Ctrl+U</span>
                </button>
                <button type="button" className="menu-item" disabled={props.selectedCount < 2} onClick={() => act(props.onCombine)}>
                  <span>Combinar Curvas</span>
                  <span className="menu-kbd">Ctrl+L</span>
                </button>
                <button type="button" className="menu-item" disabled={props.selectedCount !== 1} onClick={() => act(props.onBreakApart)}>
                  <span>Separar Curva</span>
                  <span className="menu-kbd">Ctrl+K</span>
                </button>
                <button type="button" className="menu-item" disabled={props.selectedCount < 1} onClick={() => act(props.onConvertToCurves)}>
                  <span>Converter em Curvas</span>
                  <span className="menu-kbd">Ctrl+Q</span>
                </button>
                {props.onToggleConstruction && (
                  <button type="button" className="menu-item" disabled={props.selectedCount < 1} onClick={() => act(props.onToggleConstruction!)}>
                    <span>Alternar Geometria de Construção</span>
                    <span className="menu-kbd">X</span>
                  </button>
                )}
                <div className="menu-divider" />
                <button type="button" className="menu-item" disabled={props.selectedCount !== 2} onClick={() => act(() => props.onBoolean("weld"))}>
                  <span>Modelagem: Soldar</span>
                  <span className="menu-kbd" />
                </button>
                <button type="button" className="menu-item" disabled={props.selectedCount !== 2} onClick={() => act(() => props.onBoolean("trim"))}>
                  <span>Modelagem: Aparar</span>
                  <span className="menu-kbd" />
                </button>
                <button type="button" className="menu-item" disabled={props.selectedCount !== 2} onClick={() => act(() => props.onBoolean("front_minus_back"))}>
                  <span>Modelagem: Frente menos Verso</span>
                  <span className="menu-kbd" />
                </button>
                <button type="button" className="menu-item" disabled={props.selectedCount !== 2} onClick={() => act(() => props.onBoolean("back_minus_front"))}>
                  <span>Modelagem: Verso menos Frente</span>
                  <span className="menu-kbd" />
                </button>
                {props.onAutoBoundary && (
                  <button type="button" className="menu-item" disabled={props.selectedCount < 1} onClick={() => act(props.onAutoBoundary!)}>
                    <span>Limite Automático (AutoBoundary)</span>
                    <span className="menu-kbd" />
                  </button>
                )}
                {props.onOpenArrayModal && (
                  <button type="button" className="menu-item" disabled={props.selectedCount < 1} onClick={() => act(() => props.onOpenArrayModal!("rect"))}>
                    <span>Matriz / Repetição / Contorno...</span>
                    <span className="menu-kbd" />
                  </button>
                )}
                <button type="button" className="menu-item" disabled={props.selectedCount < 1} onClick={() => act(() => props.onMirror(true))}>
                  <span>Espelhar Horizontal</span>
                  <span className="menu-kbd" />
                </button>
                <button type="button" className="menu-item" disabled={props.selectedCount < 1} onClick={() => act(() => props.onOffset(0.15))}>
                  <span>Offset / Contorno +0.15 mm</span>
                  <span className="menu-kbd" />
                </button>
              </div>
            )}

            {openMenu === key && key === "cam" && (
              <div className="menu-dropdown">
                <button type="button" className="menu-item" onClick={() => act(props.onRunCam)}>
                  <span>Otimizar & Simular Trajetória</span>
                  <span className="menu-kbd">S</span>
                </button>
                {props.onOpenSketchModal && (
                  <button type="button" className="menu-item" onClick={() => act(props.onOpenSketchModal!)}>
                    <span>Parâmetros &amp; Variáveis Globais (fx)...</span>
                    <span className="menu-kbd" />
                  </button>
                )}
                {props.onSelectDimensionTool && (
                  <button type="button" className="menu-item" onClick={() => act(props.onSelectDimensionTool!)}>
                    <span>Ferramenta Cota Inteligente</span>
                    <span className="menu-kbd">D</span>
                  </button>
                )}
                <div className="menu-divider" />
                <button type="button" className="menu-item" onClick={() => act(props.onAutoFix)}>
                  <span>Verificar & Corrigir Defeitos</span>
                  <span className="menu-kbd" />
                </button>
                <button type="button" className="menu-item" onClick={() => act(props.onCompilePhSoft)}>
                  <span>Compilar Job PhSoft34</span>
                  <span className="menu-kbd" />
                </button>
              </div>
            )}

            {openMenu === key && key === "machine" && (
              <div className="menu-dropdown">
                <button type="button" className="menu-item" onClick={() => act(props.onOpenMachineModal)}>
                  <span>Telemetria & Calibração...</span>
                  <span className="menu-kbd" />
                </button>
              </div>
            )}

            {openMenu === key && key === "help" && (
              <div className="menu-dropdown">
                <button type="button" className="menu-item" onClick={() => act(props.onShowShortcuts)}>
                  <span>Atalhos Estilo CorelDRAW</span>
                  <span className="menu-kbd">F1</span>
                </button>
              </div>
            )}
          </div>
        ))}
      </div>

      <div className="menu-bar-right mono">
        <IconHoneycombCluster size={18} />
        <span>{props.docName}</span>
        <span>·</span>
        <span style={{ display: "inline-flex", alignItems: "center", gap: 4, color: "var(--gold-hover)" }}>
          <IconBeeHex size={13} />
          BeeWorks Desktop
        </span>
      </div>
    </div>
  );
}
