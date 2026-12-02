interface IconProps {
  size?: number;
}

export function IconNewDoc({ size = 16 }: IconProps) {
  return (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="none">
      <path d="M4.5 2.5H12L15.5 6V17.5H4.5V2.5Z" stroke="currentColor" strokeWidth="1.5" strokeLinejoin="miter" />
      <path d="M12 2.5V6H15.5" stroke="currentColor" strokeWidth="1.5" />
    </svg>
  );
}

export function IconImport({ size = 16 }: IconProps) {
  return (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="none">
      <path d="M2.5 5H8L9.5 7H17.5V16.5H2.5V5Z" stroke="currentColor" strokeWidth="1.5" strokeLinejoin="miter" />
      <path d="M10 9.5V14.2M10 14.2L7.5 11.8M10 14.2L12.5 11.8" stroke="#F5B800" strokeWidth="1.5" />
    </svg>
  );
}

export function IconExport({ size = 16 }: IconProps) {
  return (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="none">
      <path d="M3.5 3.5H14L16.5 6V16.5H3.5V3.5Z" stroke="currentColor" strokeWidth="1.5" />
      <path d="M10 13.5V8.5M10 8.5L7.6 10.8M10 8.5L12.4 10.8" stroke="#38BDF8" strokeWidth="1.5" />
    </svg>
  );
}

export function IconUndo({ size = 16 }: IconProps) {
  return (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="none">
      <path d="M7.5 5.5L3.5 9.5L7.5 13.5" stroke="currentColor" strokeWidth="1.5" />
      <path d="M4 9.5H12.5C14.7 9.5 16.5 11.3 16.5 13.5V14.5" stroke="currentColor" strokeWidth="1.5" />
    </svg>
  );
}

export function IconRedo({ size = 16 }: IconProps) {
  return (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="none">
      <path d="M12.5 5.5L16.5 9.5L12.5 13.5" stroke="currentColor" strokeWidth="1.5" />
      <path d="M16 9.5H7.5C5.3 9.5 3.5 11.3 3.5 13.5V14.5" stroke="currentColor" strokeWidth="1.5" />
    </svg>
  );
}

export function IconCopy({ size = 16 }: IconProps) {
  return (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="none">
      <rect x="6.5" y="6.5" width="9" height="10" stroke="currentColor" strokeWidth="1.5" />
      <path d="M4.5 13.5V4.5H12.5" stroke="currentColor" strokeWidth="1.5" />
    </svg>
  );
}

export function IconPaste({ size = 16 }: IconProps) {
  return (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="none">
      <rect x="4.5" y="4.5" width="11" height="12.5" stroke="currentColor" strokeWidth="1.5" />
      <rect x="7.5" y="2.5" width="5" height="3" stroke="currentColor" strokeWidth="1.4" />
    </svg>
  );
}

export function IconDuplicate({ size = 16 }: IconProps) {
  return (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="none">
      <rect x="3.5" y="6.5" width="8" height="8" stroke="currentColor" strokeWidth="1.5" />
      <rect x="8.5" y="3.5" width="8" height="8" stroke="#F5B800" strokeWidth="1.5" />
    </svg>
  );
}

export function IconMirrorH({ size = 15 }: IconProps) {
  return (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="none">
      <line x1="10" y1="3" x2="10" y2="17" stroke="#A3A8B3" strokeWidth="1.2" strokeDasharray="2 2" />
      <polygon points="3,10 8,5 8,15" stroke="currentColor" strokeWidth="1.4" />
      <polygon points="17,10 12,5 12,15" fill="currentColor" />
    </svg>
  );
}

export function IconMirrorV({ size = 15 }: IconProps) {
  return (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="none">
      <line x1="3" y1="10" x2="17" y2="10" stroke="#A3A8B3" strokeWidth="1.2" strokeDasharray="2 2" />
      <polygon points="10,3 5,8 15,8" stroke="currentColor" strokeWidth="1.4" />
      <polygon points="10,17 5,12 15,12" fill="currentColor" />
    </svg>
  );
}

export function IconGroup({ size = 15 }: IconProps) {
  return (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="none">
      <rect x="4" y="4" width="7" height="7" stroke="currentColor" strokeWidth="1.4" />
      <rect x="9" y="9" width="7" height="7" stroke="currentColor" strokeWidth="1.4" />
      <rect x="2" y="2" width="2.5" height="2.5" fill="#F5B800" />
      <rect x="15.5" y="2" width="2.5" height="2.5" fill="#F5B800" />
      <rect x="2" y="15.5" width="2.5" height="2.5" fill="#F5B800" />
      <rect x="15.5" y="15.5" width="2.5" height="2.5" fill="#F5B800" />
    </svg>
  );
}

export function IconUngroup({ size = 15 }: IconProps) {
  return (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="none">
      <rect x="3.5" y="3.5" width="6.5" height="6.5" stroke="currentColor" strokeWidth="1.4" />
      <rect x="10" y="10" width="6.5" height="6.5" stroke="#38BDF8" strokeWidth="1.4" />
    </svg>
  );
}

export function IconCombine({ size = 15 }: IconProps) {
  return (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="none">
      <rect x="3.5" y="3.5" width="13" height="13" stroke="currentColor" strokeWidth="1.4" />
      <rect x="7" y="7" width="6" height="6" stroke="#38BDF8" strokeWidth="1.4" />
    </svg>
  );
}

export function IconBreakApart({ size = 15 }: IconProps) {
  return (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="none">
      <rect x="3" y="4" width="7" height="12" stroke="currentColor" strokeWidth="1.4" />
      <rect x="11" y="6" width="6" height="8" stroke="#F5B800" strokeWidth="1.4" />
    </svg>
  );
}

export function IconWeld({ size = 15 }: IconProps) {
  return (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="none">
      <path d="M3.5 5.5H11V8.5H16.5V15.5H9V12.5H3.5V5.5Z" stroke="currentColor" strokeWidth="1.5" />
    </svg>
  );
}

export function IconTrim({ size = 15 }: IconProps) {
  return (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="none">
      <path d="M3.5 5H12V8.5H8.5V13.5H3.5V5Z" stroke="currentColor" strokeWidth="1.5" />
      <rect x="9" y="9" width="7.5" height="7" stroke="#38BDF8" strokeWidth="1.3" strokeDasharray="2 1.5" />
    </svg>
  );
}

export function IconIntersect({ size = 15 }: IconProps) {
  return (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="none">
      <rect x="3.5" y="4" width="8.5" height="8.5" stroke="#A3A8B3" strokeWidth="1.2" strokeDasharray="2 1.5" />
      <rect x="8" y="8" width="8.5" height="8.5" stroke="#A3A8B3" strokeWidth="1.2" strokeDasharray="2 1.5" />
      <rect x="8" y="8" width="4" height="4.5" fill="#F5B800" />
    </svg>
  );
}

export function IconAlign({ dir, size = 15 }: { dir: "p" | "l" | "c" | "r" | "t" | "e" | "b"; size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="none">
      {dir === "p" && (
        <>
          <rect x="2.5" y="3.5" width="15" height="13" stroke="#A3A8B3" strokeWidth="1.2" strokeDasharray="2 1.5" />
          <rect x="6.5" y="6.5" width="7" height="7" stroke="#F5B800" strokeWidth="1.5" />
        </>
      )}
      {dir === "l" && (
        <>
          <line x1="3.5" y1="3" x2="3.5" y2="17" stroke="#F5B800" strokeWidth="1.5" />
          <rect x="5.5" y="5" width="10" height="4" stroke="currentColor" strokeWidth="1.4" />
          <rect x="5.5" y="11" width="6.5" height="4" stroke="currentColor" strokeWidth="1.4" />
        </>
      )}
      {dir === "c" && (
        <>
          <line x1="10" y1="3" x2="10" y2="17" stroke="#F5B800" strokeWidth="1.4" />
          <rect x="4" y="5" width="12" height="4" stroke="currentColor" strokeWidth="1.4" />
          <rect x="6" y="11" width="8" height="4" stroke="currentColor" strokeWidth="1.4" />
        </>
      )}
      {dir === "r" && (
        <>
          <line x1="16.5" y1="3" x2="16.5" y2="17" stroke="#F5B800" strokeWidth="1.5" />
          <rect x="4.5" y="5" width="10" height="4" stroke="currentColor" strokeWidth="1.4" />
          <rect x="8" y="11" width="6.5" height="4" stroke="currentColor" strokeWidth="1.4" />
        </>
      )}
      {dir === "t" && (
        <>
          <line x1="3" y1="3.5" x2="17" y2="3.5" stroke="#F5B800" strokeWidth="1.5" />
          <rect x="5" y="5.5" width="4" height="10" stroke="currentColor" strokeWidth="1.4" />
          <rect x="11" y="5.5" width="4" height="6.5" stroke="currentColor" strokeWidth="1.4" />
        </>
      )}
      {dir === "e" && (
        <>
          <line x1="3" y1="10" x2="17" y2="10" stroke="#F5B800" strokeWidth="1.4" />
          <rect x="5" y="4" width="4" height="12" stroke="currentColor" strokeWidth="1.4" />
          <rect x="11" y="6" width="4" height="8" stroke="currentColor" strokeWidth="1.4" />
        </>
      )}
      {dir === "b" && (
        <>
          <line x1="3" y1="16.5" x2="17" y2="16.5" stroke="#F5B800" strokeWidth="1.5" />
          <rect x="5" y="4.5" width="4" height="10" stroke="currentColor" strokeWidth="1.4" />
          <rect x="11" y="8" width="4" height="6.5" stroke="currentColor" strokeWidth="1.4" />
        </>
      )}
    </svg>
  );
}

export function IconKerf({ sign, size = 15 }: { sign: "+" | "-"; size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="none">
      <rect x="6" y="6" width="8" height="8" stroke="currentColor" strokeWidth="1.3" />
      <rect
        x={sign === "+" ? 3 : 8}
        y={sign === "+" ? 3 : 8}
        width={sign === "+" ? 14 : 4}
        height={sign === "+" ? 14 : 4}
        stroke="#F5B800"
        strokeWidth="1.3"
        strokeDasharray="2 1.5"
      />
    </svg>
  );
}

export function IconConvertToCurves({ size = 15 }: IconProps) {
  return (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="none">
      <path d="M4 15C5 6 14 5 16 14" stroke="currentColor" strokeWidth="1.5" />
      <rect x="2.5" y="13.5" width="3" height="3" fill="#F5B800" />
      <rect x="14.5" y="12.5" width="3" height="3" fill="#F5B800" />
    </svg>
  );
}

export function IconNudge({ size = 15 }: IconProps) {
  return (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="none">
      <rect x="7" y="7" width="6" height="6" stroke="#F5B800" strokeWidth="1.5" />
      <path d="M10 2L8.2 4.5H11.8L10 2Z" fill="currentColor" />
      <path d="M10 18L8.2 15.5H11.8L10 18Z" fill="currentColor" />
      <path d="M2 10L4.5 8.2V11.8L2 10Z" fill="currentColor" />
      <path d="M18 10L15.5 8.2V11.8L18 10Z" fill="currentColor" />
    </svg>
  );
}

export function IconBeeHex({ size = 14 }: IconProps) {
  return (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="none" aria-hidden="true">
      <polygon
        points="10,2 17,6 17,14 10,18 3,14 3,6"
        stroke="#F5B800"
        strokeWidth="1.6"
        fill="#2E260C"
      />
      <circle cx="10" cy="8.2" r="2" fill="#F5B800" />
      <ellipse cx="10" cy="12.8" rx="2.6" ry="2.2" fill="#F5B800" />
    </svg>
  );
}

export function IconHoneycombCluster({ size = 44 }: IconProps) {
  return (
    <svg width={size} height={size} viewBox="0 0 48 48" fill="none" aria-hidden="true">
      <polygon points="16,4 25,9 25,19 16,24 7,19 7,9" stroke="#F5B800" strokeWidth="1.3" />
      <polygon points="32,13 41,18 41,28 32,33 23,28 23,18" stroke="#F5B800" strokeWidth="1.3" />
      <polygon points="16,24 25,29 25,39 16,44 7,39 7,29" stroke="#F5B800" strokeWidth="1.3" />
    </svg>
  );
}

export function IconFitBed({ size = 15 }: IconProps) {
  return (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="none">
      <rect x="3" y="3" width="14" height="14" stroke="currentColor" strokeWidth="1.4" strokeDasharray="2 2" />
      <rect x="6.5" y="6.5" width="7" height="7" stroke="#F5B800" strokeWidth="1.5" />
    </svg>
  );
}

export function IconRulers({ size = 15 }: IconProps) {
  return (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="none">
      <path d="M3.5 4H16.5V8H8V16.5H3.5V4Z" stroke="currentColor" strokeWidth="1.4" />
      <line x1="10" y1="4" x2="10" y2="6.2" stroke="#F5B800" strokeWidth="1.2" />
      <line x1="13" y1="4" x2="13" y2="6.2" stroke="#F5B800" strokeWidth="1.2" />
      <line x1="3.5" y1="10.5" x2="5.7" y2="10.5" stroke="#F5B800" strokeWidth="1.2" />
      <line x1="3.5" y1="13.5" x2="5.7" y2="13.5" stroke="#F5B800" strokeWidth="1.2" />
    </svg>
  );
}

export function IconGrid({ size = 15 }: IconProps) {
  return (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="none">
      <path d="M3.5 7.5H16.5M3.5 12.5H16.5M7.5 3.5V16.5M12.5 3.5V16.5" stroke="currentColor" strokeWidth="1.3" />
    </svg>
  );
}

export function IconGuides({ size = 15 }: IconProps) {
  return (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="none">
      <line x1="3.5" y1="10" x2="16.5" y2="10" stroke="#38BDF8" strokeWidth="1.5" strokeDasharray="2.2 1.8" />
      <line x1="10" y1="3.5" x2="10" y2="16.5" stroke="#38BDF8" strokeWidth="1.5" strokeDasharray="2.2 1.8" />
    </svg>
  );
}

export function IconMagnet({ size = 15 }: IconProps) {
  return (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="none">
      <path d="M6 4V11C6 13.8 7.8 15.5 10 15.5C12.2 15.5 14 13.8 14 11V4" stroke="currentColor" strokeWidth="1.6" />
      <line x1="4.5" y1="6.5" x2="7.5" y2="6.5" stroke="#F5B800" strokeWidth="1.6" />
      <line x1="12.5" y1="6.5" x2="15.5" y2="6.5" stroke="#F5B800" strokeWidth="1.6" />
    </svg>
  );
}

export function IconOpenProject({ size = 16 }: IconProps) {
  return (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="none">
      <path d="M2.5 5H8L9.5 7H17.5V16H2.5V5Z" stroke="currentColor" strokeWidth="1.45" />
      <text x="5.2" y="13.8" fill="#F5B800" fontSize="6.4" fontWeight="700" fontFamily="monospace">.bw</text>
    </svg>
  );
}

export function IconSaveProject({ size = 16 }: IconProps) {
  return (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="none">
      <path d="M3.5 3.5H14L16.5 6V16.5H3.5V3.5Z" stroke="currentColor" strokeWidth="1.45" />
      <rect x="6" y="3.5" width="6" height="4" stroke="#F5B800" strokeWidth="1.2" />
      <rect x="6" y="11" width="8" height="5.5" stroke="#2DD4BF" strokeWidth="1.2" />
    </svg>
  );
}

export function IconDimToggle({ size = 15 }: IconProps) {
  return (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="none">
      <line x1="3" y1="5" x2="3" y2="15" stroke="currentColor" strokeWidth="1.3" />
      <line x1="17" y1="5" x2="17" y2="15" stroke="currentColor" strokeWidth="1.3" />
      <line x1="4.5" y1="10" x2="15.5" y2="10" stroke="#38BDF8" strokeWidth="1.4" />
      <polygon points="3.5,10 6.5,8.2 6.5,11.8" fill="#38BDF8" />
      <polygon points="16.5,10 13.5,8.2 13.5,11.8" fill="#38BDF8" />
    </svg>
  );
}
