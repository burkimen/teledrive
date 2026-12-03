import React from "react";
import Icon from "./Icon";

export default function SegmentedTabs({ items, value, onChange }) {
  return (
    <div className="segmented" role="tablist">
      {items.map((item) => (
        <button
          key={item.id}
          role="tab"
          aria-selected={value === item.id}
          className={"seg" + (value === item.id ? " active" : "")}
          onClick={() => onChange(item.id)}
        >
          <Icon name={item.icon} size={16}/> {item.label}
        </button>
      ))}
    </div>
  );
}
