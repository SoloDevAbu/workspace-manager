import { createElement } from "react";
import * as glyph from "lucide";

// Our icons only vary by accessible label. Reuse immutable SVG children.
function icon(nodes: typeof glyph.Star) {
  const shapes = nodes.map(([tag, attributes], key) =>
    createElement(tag, { ...attributes, key }),
  );
  return function Icon({ "aria-label": label }: { "aria-label"?: string }) {
    return (
      <svg
        viewBox="0 0 24 24"
        fill="none"
        stroke="currentColor"
        strokeLinecap="round"
        strokeLinejoin="round"
        aria-hidden={!label}
        aria-label={label}
      >
        {shapes}
      </svg>
    );
  };
}
export const AppWindow = icon(glyph.AppWindow);
export const BookOpen = icon(glyph.BookOpen);
export const BriefcaseBusiness = icon(glyph.BriefcaseBusiness);
export const Check = icon(glyph.Check);
export const ChevronDown = icon(glyph.ChevronDown);
export const Clock3 = icon(glyph.Clock3);
export const CodeXml = icon(glyph.CodeXml);
export const Ellipsis = icon(glyph.Ellipsis);
export const Folder = icon(glyph.Folder);
export const Layers3 = icon(glyph.Layers3);
export const LayoutGrid = icon(glyph.LayoutGrid);
export const List = icon(glyph.List);
export const Music = icon(glyph.Music);
export const Palette = icon(glyph.Palette);
export const Plus = icon(glyph.Plus);
export const Search = icon(glyph.Search);
export const Settings2 = icon(glyph.Settings2);
export const Star = icon(glyph.Star);
export const X = icon(glyph.X);
export const Scan = icon(glyph.Scan);
export const History = icon(glyph.History);
export const Undo = icon(glyph.Undo2);
export const Previous = icon(glyph.ArrowLeftRight);
export const Play = icon(glyph.Play);
