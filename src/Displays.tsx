import { useState } from "react";
import type { Layout } from "./native";
import type { Workspace } from "./model";
import type { Display } from "./detection";
import { Restore } from "./Restore";
import { rect } from "./RunningApps";

export function MapView({
  screens,
  title,
}: {
  screens: Display[];
  title: string;
}) {
  const boxes = screens.map((d) => d.bounds);
  const x = Math.min(...boxes.map((b) => b.x)),
    y = Math.min(...boxes.map((b) => b.y));
  return (
    <div>
      <strong>{title}</strong>
      {boxes.length > 0 ? (
        <svg
          aria-hidden="true"
          viewBox={[
            x,
            y,
            Math.max(...boxes.map((b) => b.x + b.width)) - x,
            Math.max(...boxes.map((b) => b.y + b.height)) - y,
          ].join(" ")}
        >
          {boxes.map((b, i) => (
            <g key={i}>
              <rect
                {...b}
                rx={Math.min(b.width, b.height) / 18}
                fill="currentColor"
                fillOpacity={screens[i]?.primary ? 0.19 : 0.06}
                stroke="currentColor"
                strokeWidth="2"
                vectorEffect="non-scaling-stroke"
              />
              <text
                x={b.x + b.width / 2}
                y={b.y + b.height / 2}
                textAnchor="middle"
                dominantBaseline="central"
                fill="currentColor"
                style={{ fontSize: Math.min(b.width, b.height) / 3 }}
              >
                {i + 1}
              </text>
            </g>
          ))}
        </svg>
      ) : (
        <p>Unavailable</p>
      )}
      {screens.map(({ bounds: b, scale, primary, work }, i) => (
        <details key={i}>
          <summary>
            {i + 1} · {b.width}×{b.height}
          </summary>
          {primary && "Primary · "}
          {b.width > b.height
            ? "Landscape"
            : b.width === b.height
              ? "Square"
              : "Portrait"}{" "}
          · {scale ?? "?"}×
          <small>
            {rect(b)} · Work area · {rect(work)}
          </small>
        </details>
      ))}
    </div>
  );
}

export function Displays({
  data: { displays, mapping: m },
  item,
}: {
  data: Layout;
  item: Workspace;
}) {
  const [choices, set] = useState<(number | null)[]>(() =>
    displays.map(() => null),
  );
  return (
    <>
      <section className="screens guidance">
        <div>
          <MapView screens={displays} title="Saved" />
          <MapView screens={m?.current ?? []} title="Connected" />
        </div>
        {m?.routes.map(({ to, reason }, i) => (
          <label key={i}>
            Display {i + 1}
            <select
              value={choices[i] ?? ""}
              onChange={(e) =>
                set(
                  choices.map((v, j) =>
                    i === j
                      ? e.target.value === ""
                        ? null
                        : Number(e.target.value)
                      : v,
                  ),
                )
              }
            >
              <option value="">
                Auto → {to + 1} · {reason}
              </option>
              {m.current.map((_, j) => (
                <option key={j} value={j}>
                  Display {j + 1}
                </option>
              ))}
            </select>
          </label>
        ))}
        {m && (
          <small>
            Changes apply to this restore only. When displays share a
            destination, normal windows tile by source display.
          </small>
        )}
      </section>
      <Restore
        item={item}
        mapping={
          m && choices.some((c) => c !== null)
            ? { revision: m.revision, choices }
            : undefined
        }
      />
    </>
  );
}
