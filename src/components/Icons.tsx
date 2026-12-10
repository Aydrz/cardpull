import type { SVGProps } from "react";

type IconProps = SVGProps<SVGSVGElement>;

const base: IconProps = {
  viewBox: "0 0 20 20",
  fill: "none",
  stroke: "currentColor",
  strokeWidth: 1.65,
  strokeLinecap: "round",
  strokeLinejoin: "round",
  "aria-hidden": true,
};

export function IconCard(props: IconProps) {
  return (
    <svg {...base} {...props}>
      <path d="M5 2.5H12.5L15.5 5.5V17.5H5V2.5Z" />
      <path d="M7.5 5.5V8M10 5.5V8M12.5 5.5V7.5" />
    </svg>
  );
}

export function IconFolder(props: IconProps) {
  return (
    <svg {...base} {...props}>
      <path d="M2.5 4.5H7.5L9.5 6.5H17.5V15.5H2.5V4.5Z" />
    </svg>
  );
}

export function IconRefresh(props: IconProps) {
  return (
    <svg {...base} {...props}>
      <path d="M16 10A6 6 0 1 1 14.2 5.7" />
      <path d="M16 3.5V6.5H13" />
    </svg>
  );
}

export function IconHistory(props: IconProps) {
  return (
    <svg {...base} {...props}>
      <circle cx="10" cy="10" r="6.5" />
      <path d="M10 6.5V10L12.5 11.5" />
    </svg>
  );
}

export function IconSliders(props: IconProps) {
  return (
    <svg {...base} {...props}>
      <path d="M3 6H17M3 10H17M3 14H17" />
      <rect x="6" y="4.5" width="2.5" height="3" rx="0.8" fill="currentColor" stroke="none" />
      <rect x="12" y="8.5" width="2.5" height="3" rx="0.8" fill="currentColor" stroke="none" />
      <rect x="7.5" y="12.5" width="2.5" height="3" rx="0.8" fill="currentColor" stroke="none" />
    </svg>
  );
}

export function IconSun(props: IconProps) {
  return (
    <svg {...base} {...props}>
      <circle cx="10" cy="10" r="3.2" />
      <path d="M10 2.5V4.2M10 15.8V17.5M2.5 10H4.2M15.8 10H17.5M4.7 4.7L5.9 5.9M14.1 14.1L15.3 15.3M15.3 4.7L14.1 5.9M5.9 14.1L4.7 15.3" />
    </svg>
  );
}

export function IconMoon(props: IconProps) {
  return (
    <svg {...base} {...props}>
      <path d="M15.5 12.2A5.8 5.8 0 0 1 7.8 4.5A6 6 0 1 0 15.5 12.2Z" />
    </svg>
  );
}

export function IconPause(props: IconProps) {
  return (
    <svg {...base} {...props}>
      <path d="M7.5 5.5V14.5M12.5 5.5V14.5" strokeWidth={2} />
    </svg>
  );
}

export function IconPlay(props: IconProps) {
  return (
    <svg {...base} {...props}>
      <path d="M7 5L14.5 10L7 15V5Z" fill="currentColor" stroke="none" />
    </svg>
  );
}

export function IconClose(props: IconProps) {
  return (
    <svg {...base} {...props}>
      <path d="M5.5 5.5L14.5 14.5M14.5 5.5L5.5 14.5" />
    </svg>
  );
}

export function IconEject(props: IconProps) {
  return (
    <svg {...base} {...props}>
      <path d="M10 4.5L15.5 11.5H4.5L10 4.5Z" />
      <path d="M4.5 15H15.5" strokeWidth={1.85} />
    </svg>
  );
}

export function IconCheck(props: IconProps) {
  return (
    <svg {...base} {...props}>
      <path d="M4.5 10.5L8.2 14.2L15.5 6.5" strokeWidth={1.9} />
    </svg>
  );
}

export function IconAlert(props: IconProps) {
  return (
    <svg {...base} {...props}>
      <path d="M10 3.2L17.2 16H2.8L10 3.2Z" />
      <path d="M10 8V11.5M10 13.8V14.2" />
    </svg>
  );
}

export function IconTrash(props: IconProps) {
  return (
    <svg {...base} {...props}>
      <path d="M4 5.5H16M7.5 5.5V3.5H12.5V5.5M5.5 5.5L6.2 16.5H13.8L14.5 5.5" />
    </svg>
  );
}
