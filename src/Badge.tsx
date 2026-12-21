import {
  BookOpen,
  BriefcaseBusiness,
  CodeXml,
  Folder,
  Music,
  Palette,
} from "lucide-react";
import type { Draft } from "./model";
export const symbols = {
  Folder,
  Code: CodeXml,
  Book: BookOpen,
  Music,
  Briefcase: BriefcaseBusiness,
  Palette,
};
export function Badge({ item }: { item: Pick<Draft, "icon" | "color"> }) {
  const Icon = symbols[item.icon];
  return (
    <span className={"badge " + item.color}>
      <Icon />
    </span>
  );
}
