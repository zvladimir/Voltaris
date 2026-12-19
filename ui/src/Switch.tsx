/** An on / off switch (role "switch"); `label` names it for assistive technology. */
export default function Switch({
  checked,
  label,
  title,
  disabled,
  onChange,
}: {
  checked: boolean;
  label: string;
  title?: string;
  disabled?: boolean;
  onChange: (on: boolean) => void;
}) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      title={title}
      disabled={disabled}
      className={checked ? "sw on" : "sw"}
      onClick={() => onChange(!checked)}
    >
      <i />
    </button>
  );
}
