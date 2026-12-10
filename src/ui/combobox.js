import { element } from "./dom.js";

export default function combobox({ label, options, value, onchange }) {
  const select = element("select", { className: "field", "aria-label": label });
  const control = element("div", { className: "combobox" }, select);

  control.setOptions = (items, selected) => {
    const choices = items.map((option) => element("option", { value: option.value }, option.label));
    select.replaceChildren(...choices);
    select.value = selected;
    select.disabled = items.length === 0;
  };
  control.setOptions(options, value);
  select.addEventListener("change", () => onchange(select.value));

  return control;
}
