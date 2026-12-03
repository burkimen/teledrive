import React from "react";
import Icon from "./Icon";

export default function Toast({ message }) {
  if (!message) return null;
  const tone = message.tone || "info";
  return (
    <div className={"toast " + tone}>
      <Icon name={tone === "error" ? "alert" : "check"} size={17}/>
      <span>{message.text}</span>
    </div>
  );
}
