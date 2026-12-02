import type {
  BBox2,
  BezierNode,
  ExportedFileDto,
  ExportFormat,
  Layer,
  ParametricSketch,
  Point2,
  RenderEntityDto,
  SketchSolveReport,
  SketchVariable,
  SubPath,
} from "../types/beeworks";

const KAPPA = 0.5522847498307936;
const MM_TO_PDF_PT = 72.0 / 25.4;

export interface ParsedShapeWeb {
  subpaths: SubPath[];
  penIndex: number;
  name: string;
}

export function buildEllipseSubPathWeb(cx: number, cy: number, rx: number, ry: number): SubPath {
  const kx = rx * KAPPA;
  const ky = ry * KAPPA;
  return {
    closed: true,
    nodes: [
      {
        pos: { x: cx + rx, y: cy },
        handle_in: { x: cx + rx, y: cy - ky },
        handle_out: { x: cx + rx, y: cy + ky },
        node_type: "Symmetrical",
      },
      {
        pos: { x: cx, y: cy + ry },
        handle_in: { x: cx + kx, y: cy + ry },
        handle_out: { x: cx - kx, y: cy + ry },
        node_type: "Symmetrical",
      },
      {
        pos: { x: cx - rx, y: cy },
        handle_in: { x: cx - rx, y: cy + ky },
        handle_out: { x: cx - rx, y: cy - ky },
        node_type: "Symmetrical",
      },
      {
        pos: { x: cx, y: cy - ry },
        handle_in: { x: cx - kx, y: cy - ry },
        handle_out: { x: cx + kx, y: cy - ry },
        node_type: "Symmetrical",
      },
    ],
  };
}

export function filletSubPathCorners(
  subpaths: SubPath[],
  radiusMm: number,
  onlyNodes?: Array<[number, number]>
): SubPath[] {
  if (!Number.isFinite(radiusMm) || radiusMm <= 1e-4) return subpaths;
  const hasFilter = Boolean(onlyNodes && onlyNodes.length > 0);
  return subpaths.map((sp, spIdx) => {
    const n = sp.nodes.length;
    if (n < 3) return sp;
    const out: BezierNode[] = [];
    for (let i = 0; i < n; i++) {
      const curr = sp.nodes[i];
      const eligible = sp.closed || (i > 0 && i + 1 < n);
      const inFilter =
        !hasFilter || Boolean(onlyNodes?.some(([si, ni]) => si === spIdx && ni === i));
      if (!eligible || !inFilter || curr.handle_in || curr.handle_out) {
        out.push({ ...curr });
        continue;
      }
      const prev = sp.nodes[(i + n - 1) % n];
      const next = sp.nodes[(i + 1) % n];
      if (prev.handle_out || next.handle_in) {
        out.push({ ...curr });
        continue;
      }
      const vpx = prev.pos.x - curr.pos.x;
      const vpy = prev.pos.y - curr.pos.y;
      const vnx = next.pos.x - curr.pos.x;
      const vny = next.pos.y - curr.pos.y;
      const lenP = Math.hypot(vpx, vpy);
      const lenN = Math.hypot(vnx, vny);
      if (lenP < 1e-5 || lenN < 1e-5) {
        out.push({ ...curr });
        continue;
      }
      const upx = vpx / lenP;
      const upy = vpy / lenP;
      const unx = vnx / lenN;
      const uny = vny / lenN;
      const dot = Math.max(-1, Math.min(1, upx * unx + upy * uny));
      const theta = Math.acos(dot);
      if (theta < 0.05 || theta > Math.PI - 0.05) {
        out.push({ ...curr });
        continue;
      }
      const tanHalf = Math.tan(theta * 0.5);
      if (tanHalf <= 1e-6) {
        out.push({ ...curr });
        continue;
      }
      const d = Math.min(radiusMm / tanHalf, Math.min(lenP, lenN) * 0.45);
      if (d <= 1e-5) {
        out.push({ ...curr });
        continue;
      }
      const rEff = d * tanHalf;
      const sweep = Math.PI - theta;
      const k = (4.0 / 3.0) * Math.tan(sweep * 0.25) * rEff;
      const t1 = { x: curr.pos.x + upx * d, y: curr.pos.y + upy * d };
      const t2 = { x: curr.pos.x + unx * d, y: curr.pos.y + uny * d };
      out.push({
        pos: t1,
        handle_in: null,
        handle_out: { x: t1.x - upx * k, y: t1.y - upy * k },
        node_type: "Smooth",
      });
      out.push({
        pos: t2,
        handle_in: { x: t2.x - unx * k, y: t2.y - uny * k },
        handle_out: null,
        node_type: "Smooth",
      });
    }
    return { nodes: out, closed: sp.closed };
  });
}

function ptsToSubPath(pts: Point2[], closed: boolean): SubPath {
  return {
    closed,
    nodes: pts.map((p) => ({
      pos: { x: p.x, y: p.y },
      handle_in: null,
      handle_out: null,
      node_type: "Cusp",
    })),
  };
}

function parseDxfBytesWeb(text: string): ParsedShapeWeb[] {
  const rawLines = text.replace(/\r\n/g, "\n").replace(/\r/g, "\n").split("\n");
  const pairs: Array<[number, string]> = [];
  for (let i = 0; i + 1 < rawLines.length; i += 2) {
    const code = Number.parseInt(rawLines[i].trim(), 10);
    if (!Number.isNaN(code)) {
      pairs.push([code, rawLines[i + 1].trim()]);
    }
  }

  // Detect $INSUNITS unit scale (default mm)
  let scale = 1.0;
  for (let i = 0; i + 1 < pairs.length; i++) {
    if (pairs[i][0] === 9 && pairs[i][1] === "$INSUNITS") {
      for (let j = i + 1; j < Math.min(i + 4, pairs.length); j++) {
        if (pairs[j][0] === 70) {
          const u = Number.parseInt(pairs[j][1], 10);
          if (u === 1) scale = 25.4;
          else if (u === 2) scale = 304.8;
          else if (u === 5) scale = 10.0;
          else if (u === 6) scale = 1000.0;
          break;
        }
      }
      break;
    }
  }

  let inEntities = false;
  const shapes: ParsedShapeWeb[] = [];
  let idx = 0;
  const layerPenMap = new Map<string, number>();
  const allocPen = (layerName: string): number => {
    const key = layerName || "0";
    if (!layerPenMap.has(key)) {
      layerPenMap.set(key, layerPenMap.size % 16);
    }
    return layerPenMap.get(key) ?? 0;
  };

  while (idx < pairs.length) {
    const [code, val] = pairs[idx];
    if (code === 0 && val === "SECTION") {
      if (idx + 1 < pairs.length && pairs[idx + 1][0] === 2 && pairs[idx + 1][1] === "ENTITIES") {
        inEntities = true;
      }
      idx++;
      continue;
    }
    if (code === 0 && val === "ENDSEC") {
      inEntities = false;
      idx++;
      continue;
    }
    if (!inEntities || code !== 0) {
      idx++;
      continue;
    }

    const kind = val.toUpperCase();
    idx++;
    const props: Array<[number, string]> = [];
    while (idx < pairs.length && pairs[idx][0] !== 0) {
      props.push(pairs[idx]);
      idx++;
    }

    const getLayer = () => props.find((p) => p[0] === 8)?.[1] ?? "0";
    const getNum = (c: number, def = 0) => {
      const f = props.find((p) => p[0] === c);
      return f ? Number.parseFloat(f[1]) || def : def;
    };
    const pen = allocPen(getLayer());

    if (kind === "LINE") {
      const x1 = getNum(10) * scale;
      const y1 = -getNum(20) * scale;
      const x2 = getNum(11) * scale;
      const y2 = -getNum(21) * scale;
      shapes.push({
        subpaths: [ptsToSubPath([{ x: x1, y: y1 }, { x: x2, y: y2 }], false)],
        penIndex: pen,
        name: "DXF Linha",
      });
    } else if (kind === "CIRCLE") {
      const cx = getNum(10) * scale;
      const cy = -getNum(20) * scale;
      const r = Math.max(0.05, getNum(40) * scale);
      shapes.push({
        subpaths: [buildEllipseSubPathWeb(cx, cy, r, r)],
        penIndex: pen,
        name: "DXF Círculo",
      });
    } else if (kind === "ARC") {
      const cx = getNum(10) * scale;
      const cy = -getNum(20) * scale;
      const r = Math.max(0.05, getNum(40) * scale);
      const a0 = (getNum(50) * Math.PI) / 180;
      let a1 = (getNum(51) * Math.PI) / 180;
      if (a1 <= a0) a1 += Math.PI * 2;
      const steps = Math.max(12, Math.ceil(((a1 - a0) * r) / 0.5));
      const pts: Point2[] = [];
      for (let s = 0; s <= steps; s++) {
        const a = a0 + ((a1 - a0) * s) / steps;
        pts.push({ x: cx + r * Math.cos(a), y: cy - r * Math.sin(a) });
      }
      shapes.push({ subpaths: [ptsToSubPath(pts, false)], penIndex: pen, name: "DXF Arco" });
    } else if (kind === "LWPOLYLINE") {
      const closed = (getNum(70) & 1) === 1;
      const pts: Point2[] = [];
      let curX: number | null = null;
      for (const [c, v] of props) {
        if (c === 10) curX = (Number.parseFloat(v) || 0) * scale;
        else if (c === 20 && curX !== null) {
          pts.push({ x: curX, y: -(Number.parseFloat(v) || 0) * scale });
          curX = null;
        }
      }
      if (pts.length >= 2) {
        shapes.push({
          subpaths: [ptsToSubPath(pts, closed)],
          penIndex: pen,
          name: "DXF Polilinha",
        });
      }
    } else if (kind === "POLYLINE") {
      const closed = (getNum(70) & 1) === 1;
      const pts: Point2[] = [];
      while (idx < pairs.length) {
        if (pairs[idx][0] === 0 && pairs[idx][1].toUpperCase() === "VERTEX") {
          idx++;
          let vx = 0;
          let vy = 0;
          while (idx < pairs.length && pairs[idx][0] !== 0) {
            if (pairs[idx][0] === 10) vx = (Number.parseFloat(pairs[idx][1]) || 0) * scale;
            if (pairs[idx][0] === 20) vy = -(Number.parseFloat(pairs[idx][1]) || 0) * scale;
            idx++;
          }
          pts.push({ x: vx, y: vy });
        } else if (pairs[idx][0] === 0 && pairs[idx][1].toUpperCase() === "SEQEND") {
          idx++;
          while (idx < pairs.length && pairs[idx][0] !== 0) idx++;
          break;
        } else {
          break;
        }
      }
      if (pts.length >= 2) {
        shapes.push({
          subpaths: [ptsToSubPath(pts, closed)],
          penIndex: pen,
          name: "DXF Polilinha",
        });
      }
    }
  }
  return shapes;
}

function parseSvgPathData(d: string): SubPath[] {
  const tokens = d.match(/[a-zA-Z]|[-+]?(?:\d*\.\d+|\d+)(?:[eE][-+]?\d+)?/g) ?? [];
  const subpaths: SubPath[] = [];
  let i = 0;
  let cmd = "";
  let cx = 0;
  let cy = 0;
  let sx = 0;
  let sy = 0;
  let cur: BezierNode[] = [];
  const num = () => Number.parseFloat(tokens[i++] ?? "0") || 0;
  const flush = (closed: boolean) => {
    if (cur.length >= 2) subpaths.push({ nodes: cur, closed });
    cur = [];
  };
  while (i < tokens.length) {
    if (/^[a-zA-Z]$/.test(tokens[i])) {
      cmd = tokens[i++];
      if (cmd === "Z" || cmd === "z") {
        flush(true);
        cx = sx;
        cy = sy;
      }
      continue;
    }
    if (cmd === "M" || cmd === "m") {
      if (cur.length >= 2) flush(false);
      const x = num() + (cmd === "m" ? cx : 0);
      const y = num() + (cmd === "m" ? cy : 0);
      cx = sx = x;
      cy = sy = y;
      cur.push({ pos: { x, y }, handle_in: null, handle_out: null, node_type: "Cusp" });
      cmd = cmd === "m" ? "l" : "L";
    } else if (cmd === "L" || cmd === "l") {
      const x = num() + (cmd === "l" ? cx : 0);
      const y = num() + (cmd === "l" ? cy : 0);
      cx = x;
      cy = y;
      cur.push({ pos: { x, y }, handle_in: null, handle_out: null, node_type: "Cusp" });
    } else if (cmd === "H" || cmd === "h") {
      const x = num() + (cmd === "h" ? cx : 0);
      cx = x;
      cur.push({ pos: { x, y: cy }, handle_in: null, handle_out: null, node_type: "Cusp" });
    } else if (cmd === "V" || cmd === "v") {
      const y = num() + (cmd === "v" ? cy : 0);
      cy = y;
      cur.push({ pos: { x: cx, y }, handle_in: null, handle_out: null, node_type: "Cusp" });
    } else if (cmd === "C" || cmd === "c") {
      const rel = cmd === "c";
      const x1 = num() + (rel ? cx : 0);
      const y1 = num() + (rel ? cy : 0);
      const x2 = num() + (rel ? cx : 0);
      const y2 = num() + (rel ? cy : 0);
      const x = num() + (rel ? cx : 0);
      const y = num() + (rel ? cy : 0);
      if (cur.length > 0) cur[cur.length - 1].handle_out = { x: x1, y: y1 };
      cur.push({
        pos: { x, y },
        handle_in: { x: x2, y: y2 },
        handle_out: null,
        node_type: "Cusp",
      });
      cx = x;
      cy = y;
    } else {
      i++;
    }
  }
  if (cur.length >= 2) flush(false);
  return subpaths;
}

function parseSvgTextWeb(text: string): ParsedShapeWeb[] {
  const parser = new DOMParser();
  const doc = parser.parseFromString(text, "image/svg+xml");
  const shapes: ParsedShapeWeb[] = [];
  const elems = Array.from(
    doc.querySelectorAll("path, rect, circle, ellipse, line, polygon, polyline")
  );
  for (const el of elems) {
    const tag = el.tagName.toLowerCase();
    if (tag === "path") {
      const d = el.getAttribute("d") ?? "";
      const sps = parseSvgPathData(d);
      if (sps.length > 0) shapes.push({ subpaths: sps, penIndex: 0, name: "SVG Path" });
    } else if (tag === "rect") {
      const x = Number.parseFloat(el.getAttribute("x") ?? "0") || 0;
      const y = Number.parseFloat(el.getAttribute("y") ?? "0") || 0;
      const w = Number.parseFloat(el.getAttribute("width") ?? "0") || 0;
      const h = Number.parseFloat(el.getAttribute("height") ?? "0") || 0;
      if (w > 0 && h > 0) {
        shapes.push({
          subpaths: [ptsToSubPath([{ x, y }, { x: x + w, y }, { x: x + w, y: y + h }, { x, y: y + h }], true)],
          penIndex: 0,
          name: "SVG Retângulo",
        });
      }
    } else if (tag === "circle" || tag === "ellipse") {
      const cx = Number.parseFloat(el.getAttribute("cx") ?? "0") || 0;
      const cy = Number.parseFloat(el.getAttribute("cy") ?? "0") || 0;
      const rx = Number.parseFloat(el.getAttribute("rx") ?? el.getAttribute("r") ?? "0") || 0;
      const ry = Number.parseFloat(el.getAttribute("ry") ?? el.getAttribute("r") ?? "0") || 0;
      if (rx > 0 && ry > 0) {
        shapes.push({ subpaths: [buildEllipseSubPathWeb(cx, cy, rx, ry)], penIndex: 0, name: "SVG Elipse" });
      }
    } else if (tag === "line") {
      const x1 = Number.parseFloat(el.getAttribute("x1") ?? "0") || 0;
      const y1 = Number.parseFloat(el.getAttribute("y1") ?? "0") || 0;
      const x2 = Number.parseFloat(el.getAttribute("x2") ?? "0") || 0;
      const y2 = Number.parseFloat(el.getAttribute("y2") ?? "0") || 0;
      shapes.push({
        subpaths: [ptsToSubPath([{ x: x1, y: y1 }, { x: x2, y: y2 }], false)],
        penIndex: 0,
        name: "SVG Linha",
      });
    } else if (tag === "polygon" || tag === "polyline") {
      const raw = (el.getAttribute("points") ?? "").trim().split(/[\s,]+/).map(Number);
      const pts: Point2[] = [];
      for (let i = 0; i + 1 < raw.length; i += 2) {
        if (Number.isFinite(raw[i]) && Number.isFinite(raw[i + 1])) {
          pts.push({ x: raw[i], y: raw[i + 1] });
        }
      }
      if (pts.length >= 2) {
        shapes.push({
          subpaths: [ptsToSubPath(pts, tag === "polygon")],
          penIndex: 0,
          name: "SVG Polilinha",
        });
      }
    }
  }
  return shapes;
}

function parsePltTextWeb(text: string): ParsedShapeWeb[] {
  const cmds = text.split(";");
  const shapes: ParsedShapeWeb[] = [];
  let pen = 0;
  let curPts: Point2[] = [];
  let pos: Point2 = { x: 0, y: 0 };
  const flush = () => {
    if (curPts.length >= 2) {
      shapes.push({ subpaths: [ptsToSubPath(curPts, false)], penIndex: pen, name: "PLT Traço" });
    }
    curPts = [];
  };
  for (const raw of cmds) {
    const c = raw.trim();
    if (!c) continue;
    const op = c.slice(0, 2).toUpperCase();
    const args = c.slice(2).trim().split(/[\s,]+/).filter(Boolean).map(Number);
    if (op === "SP" && args[0] >= 1) {
      flush();
      pen = (Math.floor(args[0]) - 1) % 16;
    } else if (op === "PU") {
      flush();
      if (args.length >= 2) {
        pos = { x: args[0] / 40.0, y: args[1] / 40.0 };
      }
    } else if (op === "PD") {
      if (curPts.length === 0) curPts.push({ ...pos });
      for (let i = 0; i + 1 < args.length; i += 2) {
        pos = { x: args[i] / 40.0, y: args[i + 1] / 40.0 };
        curPts.push({ ...pos });
      }
    }
  }
  flush();
  return shapes;
}

export function parseVectorBytesWeb(
  filename: string,
  base64: string,
  bedW: number,
  bedH: number,
  centerOnBed: boolean
): ParsedShapeWeb[] {
  const ext = filename.split(".").pop()?.toLowerCase() ?? "";
  const bin = atob(base64);
  const text = new TextDecoder("utf-8", { fatal: false }).decode(
    Uint8Array.from(bin, (c) => c.charCodeAt(0))
  );
  let shapes: ParsedShapeWeb[];
  if (ext === "dxf") shapes = parseDxfBytesWeb(text);
  else if (ext === "svg") shapes = parseSvgTextWeb(text);
  else if (ext === "plt" || ext === "hpgl") shapes = parsePltTextWeb(text);
  else throw new Error(`Importação web direta de .${ext} requer runtime desktop Tauri.`);

  if (shapes.length === 0) {
    throw new Error(`Nenhuma geometria vetorial encontrada em ${filename}`);
  }
  if (centerOnBed) {
    let minX = Infinity;
    let minY = Infinity;
    let maxX = -Infinity;
    let maxY = -Infinity;
    for (const sh of shapes) {
      for (const sp of sh.subpaths) {
        for (const nd of sp.nodes) {
          minX = Math.min(minX, nd.pos.x);
          minY = Math.min(minY, nd.pos.y);
          maxX = Math.max(maxX, nd.pos.x);
          maxY = Math.max(maxY, nd.pos.y);
        }
      }
    }
    if (Number.isFinite(minX)) {
      const dx = bedW * 0.5 - (minX + maxX) * 0.5;
      const dy = bedH * 0.5 - (minY + maxY) * 0.5;
      for (const sh of shapes) {
        for (const sp of sh.subpaths) {
          for (const nd of sp.nodes) {
            nd.pos.x += dx;
            nd.pos.y += dy;
            if (nd.handle_in) {
              nd.handle_in.x += dx;
              nd.handle_in.y += dy;
            }
            if (nd.handle_out) {
              nd.handle_out.x += dx;
              nd.handle_out.y += dy;
            }
          }
        }
      }
    }
  }
  return shapes;
}

function toBase64Bytes(bytes: Uint8Array): string {
  let bin = "";
  for (let i = 0; i < bytes.length; i++) bin += String.fromCharCode(bytes[i]);
  return btoa(bin);
}

export function exportDocumentWeb(
  docName: string,
  bedW: number,
  bedH: number,
  layers: Layer[],
  entities: RenderEntityDto[],
  format: ExportFormat,
  onlyOutputLayers: boolean
): ExportedFileDto {
  const layerMap = new Map(layers.map((l) => [l.id, l]));
  const filtered = entities.filter((ent) => {
    if (!ent.visible || ent.is_construction) return false;
    if (onlyOutputLayers) {
      const l = layerMap.get(ent.layer_id);
      if (l && !l.params.is_output) return false;
    }
    return true;
  });
  const stem = docName.replace(/[^a-zA-Z0-9_-]/g, "_") || "projeto_beeworks";

  if (format === "svg") {
    const lines = [
      `<svg xmlns="http://www.w3.org/2000/svg" width="${bedW.toFixed(3)}mm" height="${bedH.toFixed(3)}mm" viewBox="0 0 ${bedW.toFixed(3)} ${bedH.toFixed(3)}">`,
    ];
    for (const ent of filtered) {
      const bez = ent.bezier_subpaths;
      if (bez && bez.length > 0) {
        for (const sp of bez) {
          const n = sp.nodes.length;
          if (n < 2) continue;
          let d = `M ${sp.nodes[0].pos.x.toFixed(4)} ${sp.nodes[0].pos.y.toFixed(4)}`;
          const segs = sp.closed ? n : n - 1;
          for (let i = 0; i < segs; i++) {
            const a = sp.nodes[i];
            const b = sp.nodes[(i + 1) % n];
            if (a.handle_out || b.handle_in) {
              const c1 = a.handle_out ?? a.pos;
              const c2 = b.handle_in ?? b.pos;
              d += ` C ${c1.x.toFixed(4)} ${c1.y.toFixed(4)}, ${c2.x.toFixed(4)} ${c2.y.toFixed(4)}, ${b.pos.x.toFixed(4)} ${b.pos.y.toFixed(4)}`;
            } else if (!(sp.closed && i + 1 === segs)) {
              d += ` L ${b.pos.x.toFixed(4)} ${b.pos.y.toFixed(4)}`;
            }
          }
          if (sp.closed) d += " Z";
          lines.push(`  <path d="${d}" fill="none" stroke="${ent.color_hex}" stroke-width="0.2" />`);
        }
      } else {
        for (const sp of ent.subpaths) {
          if (sp.points.length < 2) continue;
          const d =
            sp.points.map((p, idx) => `${idx === 0 ? "M" : "L"} ${p.x.toFixed(4)} ${p.y.toFixed(4)}`).join(" ") +
            (sp.closed ? " Z" : "");
          lines.push(`  <path d="${d}" fill="none" stroke="${ent.color_hex}" stroke-width="0.2" />`);
        }
      }
    }
    lines.push("</svg>\n");
    const bytes = new TextEncoder().encode(lines.join("\n"));
    return { filename: `${stem}.svg`, mime: "image/svg+xml", content_base64: toBase64Bytes(bytes), byte_len: bytes.length };
  }

  if (format === "dxf") {
    const out: string[] = [
      "0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1009\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n",
    ];
    for (const ent of filtered) {
      const pen = layerMap.get(ent.layer_id)?.params.pen_index ?? 0;
      const lname = `C${String(pen).padStart(2, "0")}`;
      for (const sp of ent.subpaths) {
        if (sp.points.length < 2) continue;
        out.push(`0\nPOLYLINE\n8\n${lname}\n66\n1\n70\n${sp.closed ? 1 : 0}\n`);
        for (const p of sp.points) {
          out.push(`0\nVERTEX\n8\n${lname}\n10\n${p.x.toFixed(4)}\n20\n${(bedH - p.y).toFixed(4)}\n30\n0.0\n`);
        }
        out.push("0\nSEQEND\n");
      }
    }
    out.push("0\nENDSEC\n0\nEOF\n");
    const bytes = new TextEncoder().encode(out.join(""));
    return { filename: `${stem}.dxf`, mime: "application/dxf", content_base64: toBase64Bytes(bytes), byte_len: bytes.length };
  }

  if (format === "plt") {
    const out: string[] = ["IN;"];
    for (const ent of filtered) {
      const pen = (layerMap.get(ent.layer_id)?.params.pen_index ?? 0) + 1;
      out.push(`SP${pen};`);
      for (const sp of ent.subpaths) {
        if (sp.points.length < 2) continue;
        const x0 = Math.round(sp.points[0].x * 40);
        const y0 = Math.round((bedH - sp.points[0].y) * 40);
        out.push(`PU${x0},${y0};`);
        for (let i = 1; i < sp.points.length; i++) {
          out.push(`PD${Math.round(sp.points[i].x * 40)},${Math.round((bedH - sp.points[i].y) * 40)};`);
        }
        if (sp.closed) out.push(`PD${x0},${y0};`);
      }
    }
    out.push("PU;", "SP0;");
    const bytes = new TextEncoder().encode(out.join("\n"));
    return { filename: `${stem}.plt`, mime: "application/vnd.hp-hpgl", content_base64: toBase64Bytes(bytes), byte_len: bytes.length };
  }

  if (format === "pdf" || format === "ai") {
    const wPt = (bedW * MM_TO_PDF_PT).toFixed(2);
    const hPt = (bedH * MM_TO_PDF_PT).toFixed(2);
    const streamCmds: string[] = ["0.5 w", "0.96 0.72 0.0 RG"];
    for (const ent of filtered) {
      for (const sp of ent.subpaths) {
        if (sp.points.length < 2) continue;
        streamCmds.push(`${(sp.points[0].x * MM_TO_PDF_PT).toFixed(2)} ${((bedH - sp.points[0].y) * MM_TO_PDF_PT).toFixed(2)} m`);
        for (let i = 1; i < sp.points.length; i++) {
          streamCmds.push(`${(sp.points[i].x * MM_TO_PDF_PT).toFixed(2)} ${((bedH - sp.points[i].y) * MM_TO_PDF_PT).toFixed(2)} l`);
        }
        if (sp.closed) streamCmds.push("h");
        streamCmds.push("S");
      }
    }
    const streamBody = streamCmds.join("\n");
    const objs = [
      "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n",
      "2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n",
      `3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 ${wPt} ${hPt}] /Contents 4 0 R >>\nendobj\n`,
      `4 0 obj\n<< /Length ${streamBody.length} >>\nstream\n${streamBody}\nendstream\nendobj\n`,
    ];
    let pdf = "%PDF-1.4\n";
    const offsets: number[] = [];
    for (const o of objs) {
      offsets.push(pdf.length);
      pdf += o;
    }
    const xrefPos = pdf.length;
    pdf += `xref\n0 ${objs.length + 1}\n0000000000 65535 f \n`;
    for (const off of offsets) pdf += `${String(off).padStart(10, "0")} 00000 n \n`;
    pdf += `trailer\n<< /Size ${objs.length + 1} /Root 1 0 R >>\nstartxref\n${xrefPos}\n%%EOF\n`;
    const bytes = new TextEncoder().encode(pdf);
    return {
      filename: `${stem}.${format}`,
      mime: format === "ai" ? "application/postscript" : "application/pdf",
      content_base64: toBase64Bytes(bytes),
      byte_len: bytes.length,
    };
  }

  if (format === "eps") {
    const wPt = (bedW * MM_TO_PDF_PT).toFixed(2);
    const hPt = (bedH * MM_TO_PDF_PT).toFixed(2);
    const ps = [
      "%!PS-Adobe-3.0 EPSF-3.0",
      "%%Creator: BeeWorks CAD/CAM Export",
      `%%BoundingBox: 0 0 ${Math.ceil(Number(wPt))} ${Math.ceil(Number(hPt))}`,
      "gsave",
      "0.5 setlinewidth 0.96 0.72 0.0 setrgbcolor",
    ];
    for (const ent of filtered) {
      for (const sp of ent.subpaths) {
        if (sp.points.length < 2) continue;
        ps.push("newpath");
        ps.push(`${(sp.points[0].x * MM_TO_PDF_PT).toFixed(3)} ${((bedH - sp.points[0].y) * MM_TO_PDF_PT).toFixed(3)} moveto`);
        for (let i = 1; i < sp.points.length; i++) {
          ps.push(`${(sp.points[i].x * MM_TO_PDF_PT).toFixed(3)} ${((bedH - sp.points[i].y) * MM_TO_PDF_PT).toFixed(3)} lineto`);
        }
        if (sp.closed) ps.push("closepath");
        ps.push("stroke");
      }
    }
    ps.push("grestore\n%%EOF\n");
    const bytes = new TextEncoder().encode(ps.join("\n"));
    return { filename: `${stem}.eps`, mime: "application/postscript", content_base64: toBase64Bytes(bytes), byte_len: bytes.length };
  }

  if (format === "png" || format === "jpg" || format === "bmp" || format === "webp") {
    const fallbackSvg = new TextEncoder().encode(
      `<svg xmlns="http://www.w3.org/2000/svg" width="${bedW}" height="${bedH}" viewBox="0 0 ${bedW} ${bedH}"></svg>`
    );
    return {
      filename: `${stem}.${format}`,
      mime: `image/${format === "jpg" ? "jpeg" : format}`,
      content_base64: toBase64Bytes(fallbackSvg),
      byte_len: fallbackSvg.length,
    };
  }

  // Simulated .rd raw header payload in web fallback
  const dummy = new Uint8Array([0xc0, 0x01, 0xe7, 0x03, 0x00, 0x00, 0xd7]);
  return { filename: `${stem}.rd`, mime: "application/octet-stream", content_base64: toBase64Bytes(dummy), byte_len: dummy.length };
}

export function evalSketchExprWeb(expr: string, vars: SketchVariable[]): number {
  const s = expr.trim();
  let pos = 0;
  const skip = () => {
    while (pos < s.length && /\s/.test(s[pos])) pos++;
  };
  const parseExpr = (): number => {
    let v = parseTerm();
    while (true) {
      skip();
      if (s[pos] === "+") {
        pos++;
        v += parseTerm();
      } else if (s[pos] === "-") {
        pos++;
        v -= parseTerm();
      } else break;
    }
    return v;
  };
  const parseTerm = (): number => {
    let v = parseFactor();
    while (true) {
      skip();
      if (s[pos] === "*") {
        pos++;
        v *= parseFactor();
      } else if (s[pos] === "/") {
        pos++;
        const r = parseFactor();
        if (Math.abs(r) <= 1e-12) throw new Error("Divisão por zero");
        v /= r;
      } else break;
    }
    return v;
  };
  const parseFactor = (): number => {
    skip();
    if (pos >= s.length) throw new Error("Expressão incompleta");
    if (s[pos] === "+") {
      pos++;
      return parseFactor();
    }
    if (s[pos] === "-") {
      pos++;
      return -parseFactor();
    }
    if (s[pos] === "(") {
      pos++;
      const v = parseExpr();
      skip();
      if (s[pos] !== ")") throw new Error("Parêntese não fechado");
      pos++;
      return v;
    }
    if (/[0-9.]/.test(s[pos])) {
      const start = pos;
      while (pos < s.length && /[0-9.,]/.test(s[pos])) pos++;
      const n = Number.parseFloat(s.slice(start, pos).replace(",", "."));
      if (!Number.isFinite(n)) throw new Error("Número inválido");
      return n;
    }
    if (/[a-zA-Z_]/.test(s[pos])) {
      const start = pos;
      while (pos < s.length && /[a-zA-Z0-9_]/.test(s[pos])) pos++;
      const ident = s.slice(start, pos);
      const v =
        vars.find((x) => x.name === ident) ??
        vars.find((x) => x.name.toLowerCase() === ident.toLowerCase());
      if (!v) throw new Error(`Variável desconhecida: ${ident}`);
      return v.value_mm;
    }
    throw new Error(`Caractere inesperado: ${s[pos]}`);
  };
  const val = parseExpr();
  skip();
  if (pos !== s.length || !Number.isFinite(val)) throw new Error(`Expressão inválida: ${expr}`);
  return val;
}

export function solveSketchWeb(sk: ParametricSketch): SketchSolveReport {
  for (const c of sk.constraints) {
    if (c.type === "distance_x_y" || c.type === "radius_or_diameter" || c.type === "angle") {
      try {
        const val = evalSketchExprWeb(c.target_expr, sk.variables);
        if (c.type === "distance_x_y") c.value_mm = Math.abs(val);
        else if (c.type === "radius_or_diameter") c.value_mm = Math.max(0.1, val);
        else c.value_deg = val;
      } catch {
        // Keep last valid numerical value
      }
    }
  }

  const fixedSet = new Set(sk.points.filter((p) => p.fixed).map((p) => p.id));
  for (const c of sk.constraints) {
    if (c.type === "fixed") fixedSet.add(c.point_id);
  }
  const ptIdx = new Map<number, number>(sk.points.map((p, i) => [p.id, i]));
  const linePts = new Map<number, [number, number]>();
  const circleInfo = new Map<number, [number, number]>();
  const freeVars: Array<{ kind: "x" | "y" | "r"; idx: number }> = [];
  const q: number[] = [];
  sk.points.forEach((p, idx) => {
    if (!fixedSet.has(p.id)) {
      freeVars.push({ kind: "x", idx });
      q.push(p.x);
      freeVars.push({ kind: "y", idx });
      q.push(p.y);
    }
  });
  sk.entities.forEach((e, idx) => {
    if (e.kind === "line") linePts.set(e.id, [e.p1, e.p2]);
    else if (e.kind === "circle") {
      circleInfo.set(e.id, [e.center, idx]);
      freeVars.push({ kind: "r", idx });
      q.push(e.radius);
    }
  });

  const evalR = (vec: number[]): number[] => {
    const pts = sk.points.map((p) => ({ x: p.x, y: p.y }));
    const radii = sk.entities.map((e) => (e.kind === "circle" ? e.radius : 0));
    freeVars.forEach((fv, vi) => {
      if (fv.kind === "x") pts[fv.idx].x = vec[vi];
      else if (fv.kind === "y") pts[fv.idx].y = vec[vi];
      else radii[fv.idx] = Math.max(0.05, vec[vi]);
    });
    const gp = (id: number) => {
      const i = ptIdx.get(id);
      return i !== undefined ? pts[i] : null;
    };
    const gl = (id: number) => {
      const p = linePts.get(id);
      if (!p) return null;
      const a = gp(p[0]);
      const b = gp(p[1]);
      return a && b ? ([a, b] as const) : null;
    };
    const res: number[] = [];
    for (const c of sk.constraints) {
      if (c.type === "coincident") {
        const a = gp(c.p1);
        const b = gp(c.p2);
        if (a && b) res.push(a.x - b.x, a.y - b.y);
      } else if (c.type === "horizontal") {
        const l = gl(c.line_id);
        if (l) res.push(l[1].y - l[0].y);
      } else if (c.type === "vertical") {
        const l = gl(c.line_id);
        if (l) res.push(l[1].x - l[0].x);
      } else if (c.type === "concentric") {
        const i1 = circleInfo.get(c.c1);
        const i2 = circleInfo.get(c.c2);
        if (i1 && i2) {
          const a = gp(i1[0]);
          const b = gp(i2[0]);
          if (a && b) res.push(a.x - b.x, a.y - b.y);
        }
      } else if (c.type === "equal_radius") {
        const i1 = circleInfo.get(c.c1);
        const i2 = circleInfo.get(c.c2);
        if (i1 && i2) res.push(radii[i1[1]] - radii[i2[1]]);
      } else if (c.type === "equal_length") {
        const a = gl(c.l1);
        const b = gl(c.l2);
        if (a && b) {
          res.push(
            Math.hypot(a[1].x - a[0].x, a[1].y - a[0].y) -
              Math.hypot(b[1].x - b[0].x, b[1].y - b[0].y)
          );
        }
      } else if (c.type === "midpoint") {
        const p = gp(c.point_id);
        const l = gl(c.line_id);
        if (p && l) res.push(p.x - 0.5 * (l[0].x + l[1].x), p.y - 0.5 * (l[0].y + l[1].y));
      } else if (c.type === "distance_x_y" && !c.reference_only) {
        const a = gp(c.p1);
        const b = gp(c.p2);
        if (a && b) {
          if (c.axis === "x") res.push(Math.abs(b.x - a.x) - c.value_mm);
          else if (c.axis === "y") res.push(Math.abs(b.y - a.y) - c.value_mm);
          else res.push(Math.hypot(b.x - a.x, b.y - a.y) - c.value_mm);
        }
      } else if (c.type === "radius_or_diameter" && !c.reference_only) {
        const ci = circleInfo.get(c.circle_id);
        if (ci) res.push((c.is_diameter ? radii[ci[1]] * 2 : radii[ci[1]]) - c.value_mm);
      }
    }
    return res;
  };

  let r = evalR(q);
  let maxRes = r.reduce((m, v) => Math.max(m, Math.abs(v)), 0);
  let lambda = 1e-3;
  const h = 1e-6;
  const nVars = q.length;
  let iters = 0;

  if (nVars > 0 && r.length > 0) {
    for (let it = 0; it < 40; it++) {
      iters = it + 1;
      if (maxRes < 1e-6) break;
      const m = r.length;
      const jac: number[][] = Array.from({ length: m }, () => new Array<number>(nVars).fill(0));
      for (let col = 0; col < nVars; col++) {
        const orig = q[col];
        q[col] = orig + h;
        const rp = evalR(q);
        q[col] = orig - h;
        const rm = evalR(q);
        q[col] = orig;
        for (let row = 0; row < m; row++) jac[row][col] = (rp[row] - rm[row]) / (2 * h);
      }
      const a: number[][] = Array.from({ length: nVars }, () => new Array<number>(nVars).fill(0));
      const b: number[] = new Array<number>(nVars).fill(0);
      for (let row = 0; row < m; row++) {
        for (let i = 0; i < nVars; i++) {
          b[i] -= jac[row][i] * r[row];
          for (let j = i; j < nVars; j++) a[i][j] += jac[row][i] * jac[row][j];
        }
      }
      for (let i = 0; i < nVars; i++) {
        for (let j = 0; j < i; j++) a[i][j] = a[j][i];
        a[i][i] += lambda;
      }
      // Gaussian elimination
      for (let col = 0; col < nVars; col++) {
        let piv = col;
        for (let row = col + 1; row < nVars; row++) {
          if (Math.abs(a[row][col]) > Math.abs(a[piv][col])) piv = row;
        }
        [a[col], a[piv]] = [a[piv], a[col]];
        [b[col], b[piv]] = [b[piv], b[col]];
        const diag = a[col][col];
        if (Math.abs(diag) <= 1e-12) continue;
        for (let row = col + 1; row < nVars; row++) {
          const f = a[row][col] / diag;
          for (let c2 = col; c2 < nVars; c2++) a[row][c2] -= f * a[col][c2];
          b[row] -= f * b[col];
        }
      }
      const delta = new Array<number>(nVars).fill(0);
      for (let i = nVars - 1; i >= 0; i--) {
        let sum = b[i];
        for (let c2 = i + 1; c2 < nVars; c2++) sum -= a[i][c2] * delta[c2];
        delta[i] = Math.abs(a[i][i]) > 1e-12 ? sum / a[i][i] : 0;
      }
      const cand = q.map((v, i) => (freeVars[i].kind === "r" ? Math.max(0.05, v + delta[i]) : v + delta[i]));
      const candR = evalR(cand);
      const curCost = r.reduce((s, v) => s + v * v, 0);
      const candCost = candR.reduce((s, v) => s + v * v, 0);
      if (candCost <= curCost + 1e-12) {
        for (let i = 0; i < nVars; i++) q[i] = cand[i];
        r = candR;
        maxRes = r.reduce((m2, v) => Math.max(m2, Math.abs(v)), 0);
        lambda = Math.max(1e-8, lambda * 0.3);
      } else {
        lambda = Math.min(1e6, lambda * 5);
      }
    }
  }

  freeVars.forEach((fv, vi) => {
    if (fv.kind === "x") sk.points[fv.idx].x = q[vi];
    else if (fv.kind === "y") sk.points[fv.idx].y = q[vi];
    else {
      const ent = sk.entities[fv.idx];
      if (ent && ent.kind === "circle") ent.radius = Math.max(0.05, q[vi]);
    }
  });

  const dof = Math.max(0, nVars - r.length);
  return {
    status:
      maxRes > 1e-3 ? "over_constrained" : dof === 0 ? "fully_constrained" : "under_constrained",
    dof,
    max_residual: maxRes,
    iterations: iters,
  };
}

export function buildSampleSketchWeb(cx: number, cy: number): ParametricSketch {
  const x0 = cx - 60;
  const y0 = cy - 30;
  const sk: ParametricSketch = {
    id: 1,
    name: "Esboço Paramétrico 01",
    points: [
      { id: 1, x: x0, y: y0, fixed: true },
      { id: 2, x: x0 + 120, y: y0, fixed: false },
      { id: 3, x: x0 + 120, y: y0 + 60, fixed: false },
      { id: 4, x: x0, y: y0 + 60, fixed: false },
      { id: 5, x: cx, y: y0, fixed: false },
      { id: 6, x: cx, y: y0 + 60, fixed: false },
      { id: 7, x: x0 + 25, y: cy, fixed: false },
      { id: 8, x: x0 + 95, y: cy, fixed: false },
    ],
    entities: [
      { kind: "line", id: 9, p1: 1, p2: 2, construction: false },
      { kind: "line", id: 10, p1: 2, p2: 3, construction: false },
      { kind: "line", id: 11, p1: 3, p2: 4, construction: false },
      { kind: "line", id: 12, p1: 4, p2: 1, construction: false },
      { kind: "line", id: 13, p1: 5, p2: 6, construction: true },
      { kind: "circle", id: 14, center: 7, radius: 4, construction: false },
      { kind: "circle", id: 15, center: 8, radius: 4, construction: false },
    ],
    variables: [
      { name: "largura", value_mm: 120, description: "Largura externa da placa" },
      { name: "altura", value_mm: 60, description: "Altura externa da placa" },
      { name: "espessura", value_mm: 3.0, description: "Espessura da chapa" },
      { name: "kerf_encaixe", value_mm: 0.15, description: "Folga de corte laser" },
    ],
    constraints: [
      { type: "horizontal", line_id: 9 },
      { type: "vertical", line_id: 10 },
      { type: "horizontal", line_id: 11 },
      { type: "vertical", line_id: 12 },
      { type: "midpoint", point_id: 5, line_id: 9 },
      { type: "midpoint", point_id: 6, line_id: 11 },
      { type: "equal_radius", c1: 14, c2: 15 },
      { type: "distance_x_y", id: 16, p1: 1, p2: 2, axis: "x", target_expr: "largura", value_mm: 120, reference_only: false },
      { type: "distance_x_y", id: 17, p1: 2, p2: 3, axis: "y", target_expr: "altura", value_mm: 60, reference_only: false },
      { type: "radius_or_diameter", id: 18, circle_id: 14, is_diameter: true, target_expr: "espessura * 2 + 2", value_mm: 8, reference_only: false },
    ],
    next_id: 19,
  };
  solveSketchWeb(sk);
  return sk;
}

export function sketchToEntitiesWeb(sk: ParametricSketch): Array<ParsedShapeWeb & { construction: boolean }> {
  const pm = new Map(sk.points.map((p) => [p.id, { x: p.x, y: p.y }]));
  const items: Array<ParsedShapeWeb & { construction: boolean }> = [];
  const realLines: Array<{ id: number; p1: number; p2: number }> = [];
  for (const e of sk.entities) {
    if (e.kind === "line") {
      if (e.construction) {
        const a = pm.get(e.p1);
        const b = pm.get(e.p2);
        if (a && b) items.push({ subpaths: [ptsToSubPath([a, b], false)], penIndex: 0, name: `Construção L${e.id}`, construction: true });
      } else realLines.push(e);
    } else if (e.kind === "circle") {
      const c = pm.get(e.center);
      if (c) items.push({ subpaths: [buildEllipseSubPathWeb(c.x, c.y, e.radius, e.radius)], penIndex: 0, name: `Esboço C${e.id}`, construction: e.construction });
    }
  }
  const used = new Array<boolean>(realLines.length).fill(false);
  let polyIdx = 1;
  for (let i = 0; i < realLines.length; i++) {
    if (used[i]) continue;
    used[i] = true;
    const chain = [realLines[i].p1, realLines[i].p2];
    while (true) {
      const tail = chain[chain.length - 1];
      if (chain.length >= 3 && tail === chain[0]) break;
      let found = -1;
      let nextP = -1;
      for (let j = 0; j < realLines.length; j++) {
        if (used[j]) continue;
        if (realLines[j].p1 === tail) {
          found = j;
          nextP = realLines[j].p2;
          break;
        }
        if (realLines[j].p2 === tail) {
          found = j;
          nextP = realLines[j].p1;
          break;
        }
      }
      if (found >= 0) {
        used[found] = true;
        chain.push(nextP);
      } else break;
    }
    const closed = chain.length >= 4 && chain[0] === chain[chain.length - 1];
    if (closed) chain.pop();
    const pts = chain.map((pid) => pm.get(pid)).filter((p): p is Point2 => Boolean(p));
    if (pts.length >= 2) {
      items.push({ subpaths: [ptsToSubPath(pts, closed)], penIndex: 0, name: `Esboço Perfil ${polyIdx++}`, construction: false });
    }
  }
  return items;
}

export function ensureBBoxWeb(subpaths: SubPath[]): BBox2 | null {
  const pts = subpaths.flatMap((sp) => sp.nodes.map((n) => n.pos));
  if (pts.length === 0) return null;
  let min_x = pts[0].x;
  let min_y = pts[0].y;
  let max_x = pts[0].x;
  let max_y = pts[0].y;
  for (const p of pts) {
    min_x = Math.min(min_x, p.x);
    min_y = Math.min(min_y, p.y);
    max_x = Math.max(max_x, p.x);
    max_y = Math.max(max_y, p.y);
  }
  return { min_x, min_y, max_x, max_y };
}
