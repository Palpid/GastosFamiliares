/**
 * Avatar — circular avatar showing initial letter with color background.
 * Uses .member-avatar CSS class from styles.css.
 */

interface AvatarProps {
  name: string;
  color: string;
  size?: 'sm' | 'md' | 'lg';
  className?: string;
}

export default function Avatar({ name, color, size = 'md', className = '' }: AvatarProps) {
  const initial = name.charAt(0).toUpperCase();
  const sizeClass = size === 'md' ? '' : `size-${size}`;

  return (
    <span
      className={`member-avatar ${sizeClass} ${className}`.trim()}
      style={{ backgroundColor: color }}
      title={name}
      aria-label={name}
    >
      {initial}
    </span>
  );
}
