import { useState, useEffect, useRef } from 'react';
import { NavLink, Link, useNavigate, useLocation } from 'react-router';
import { useAuth } from '../context/AuthContext';
import { GUEST_NAV, AUTH_NAV, visibleNav } from './navItems';
import { useIracingSurface } from '../context/FeatureFlagContext';
import NotificationsBell from './NotificationsBell';
import { breadcrumbs } from '../utils/breadcrumbs';

function NavigationMenu() {
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);
  const { user } = useAuth();
  const navItems = visibleNav(user ? AUTH_NAV : GUEST_NAV, useIracingSurface());

  useEffect(() => {
    function handleClickOutside(e: MouseEvent) {
      if (ref.current && !ref.current.contains(e.target as Node)) {
        setOpen(false);
      }
    }
    if (!open) return;
    const menu = ref.current;
    function closeOnEscape(event: KeyboardEvent) {
      if (event.key === 'Escape') {
        setOpen(false);
        menu?.querySelector('button')?.focus();
      }
    }
    menu?.addEventListener('keydown', closeOnEscape);
    document.addEventListener('mousedown', handleClickOutside);
    return () => {
      menu?.removeEventListener('keydown', closeOnEscape);
      document.removeEventListener('mousedown', handleClickOutside);
    };
  }, [open]);

  const linkClass = ({ isActive }: { isActive: boolean }) =>
    `flex items-center gap-3 px-4 py-3 transition-colors font-body-sm ${
      isActive
        ? 'bg-primary-container/10 text-primary-fixed-dim'
        : 'text-on-surface-variant hover:text-on-surface hover:bg-surface-container-highest'
    }`;

  return (
    <div
      ref={ref}
      className="relative"
      onBlur={event => {
        if (!event.currentTarget.contains(event.relatedTarget)) setOpen(false);
      }}
    >
      <button
        onClick={() => setOpen(o => !o)}
        className="flex items-center justify-center h-10 w-10 rounded-lg border border-line-2 text-on-surface-variant hover:text-on-surface hover:bg-surface-container-highest transition-colors active:scale-95"
        aria-label="Open navigation menu"
        aria-expanded={open}
      >
        <span className="material-symbols-outlined" aria-hidden="true">
          {open ? 'close' : 'menu'}
        </span>
      </button>

      {open && (
        <div className="absolute left-0 mt-2 w-56 bg-surface-container border border-line-2 rounded-xl shadow-[0_8px_32px_rgba(0,0,0,0.4)] max-h-[calc(100dvh-5rem)] overflow-y-auto z-50">
          {navItems.map(({ to, label, icon, exact }) => (
            <NavLink
              key={to}
              to={to}
              end={exact}
              onClick={() => setOpen(false)}
              className={linkClass}
            >
              <span className="material-symbols-outlined text-[18px]" aria-hidden="true">
                {icon}
              </span>
              {label}
            </NavLink>
          ))}
          {user?.role === 'Admin' && (
            <NavLink to="/admin" onClick={() => setOpen(false)} className={linkClass}>
              <span className="material-symbols-outlined text-[18px]" aria-hidden="true">
                admin_panel_settings
              </span>
              Admin Panel
            </NavLink>
          )}
        </div>
      )}
    </div>
  );
}

function ProfileDropdown() {
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);
  const navigate = useNavigate();
  const { logout } = useAuth();

  useEffect(() => {
    function handleClickOutside(e: MouseEvent) {
      if (ref.current && !ref.current.contains(e.target as Node)) {
        setOpen(false);
      }
    }
    if (open) document.addEventListener('mousedown', handleClickOutside);
    return () => document.removeEventListener('mousedown', handleClickOutside);
  }, [open]);

  async function handleLogout() {
    setOpen(false);
    await logout();
    void navigate('/login');
  }

  return (
    <div ref={ref} className="relative">
      <button
        onClick={() => setOpen(o => !o)}
        className="relative flex items-center justify-center h-10 w-10 rounded-full border-2 border-primary-container p-0.5 hover:shadow-[0_0_15px_rgba(0,224,255,0.3)] transition-all active:scale-95"
        aria-label="User menu"
        aria-expanded={open}
        aria-haspopup="true"
      >
        <div className="h-full w-full rounded-full bg-surface-container flex items-center justify-center overflow-hidden">
          <span className="material-symbols-outlined text-primary-container" aria-hidden="true">
            person
          </span>
        </div>
        <div className="absolute bottom-0 right-0 h-3 w-3 bg-primary-container border-2 border-surface rounded-full"></div>
      </button>

      {open && (
        <div className="absolute right-0 mt-2 w-44 bg-surface-container border border-line-2 rounded-xl shadow-[0_8px_32px_rgba(0,0,0,0.4)] overflow-hidden z-50">
          <Link
            to="/profile"
            onClick={() => setOpen(false)}
            className="flex items-center gap-3 px-4 py-3 text-on-surface-variant hover:text-on-surface hover:bg-surface-container-highest transition-colors font-body-sm"
          >
            <span className="material-symbols-outlined text-[18px]" aria-hidden="true">
              person
            </span>
            Profile
          </Link>
          <Link
            to="/settings"
            onClick={() => setOpen(false)}
            className="flex items-center gap-3 px-4 py-3 text-on-surface-variant hover:text-on-surface hover:bg-surface-container-highest transition-colors font-body-sm"
          >
            <span className="material-symbols-outlined text-[18px]" aria-hidden="true">
              settings
            </span>
            Settings
          </Link>
          <div className="border-t border-line-2" />
          <button
            onClick={handleLogout}
            className="flex items-center gap-3 w-full px-4 py-3 text-error hover:bg-error/10 transition-colors font-body-sm"
          >
            <span className="material-symbols-outlined text-[18px]" aria-hidden="true">
              logout
            </span>
            Logout
          </button>
        </div>
      )}
    </div>
  );
}

export default function TopNav() {
  const { user } = useAuth();
  const crumbs = breadcrumbs(useLocation().pathname);
  return (
    <nav className="bg-surface/80 backdrop-blur-xl text-primary-fixed-dim sticky top-0 w-full z-40 border-b border-line-2 shadow-[0_0_20px_rgba(0,224,255,0.15)] flex justify-between items-center px-[clamp(8px,3vw,24px)] h-16">
      <div className="flex items-center gap-3 lg:hidden">
        <NavigationMenu />
        <span className="text-[clamp(14px,2.8vw,18px)] font-extrabold tracking-tighter text-primary-fixed-dim">
          Fennec Insights
        </span>
      </div>
      {/* Breadcrumbs — fill the otherwise-empty desktop header */}
      {crumbs.length > 0 && (
        <nav
          aria-label="Breadcrumb"
          className="hidden lg:flex items-center gap-1.5 text-small-fluid"
        >
          {crumbs.map((c, i) => {
            const isLast = i === crumbs.length - 1;
            return (
              <span key={c.label} className="flex items-center gap-1.5">
                {i > 0 && (
                  <span
                    className="material-symbols-outlined text-[16px] text-on-surface-variant/40"
                    aria-hidden="true"
                  >
                    chevron_right
                  </span>
                )}
                {c.to && !isLast ? (
                  <Link
                    to={c.to}
                    className="text-on-surface-variant hover:text-on-surface transition-colors"
                  >
                    {c.label}
                  </Link>
                ) : (
                  <span
                    className={isLast ? 'text-on-surface font-medium' : 'text-on-surface-variant'}
                    aria-current={isLast ? 'page' : undefined}
                  >
                    {c.label}
                  </span>
                )}
              </span>
            );
          })}
        </nav>
      )}
      <div className="flex items-center gap-[clamp(4px,1.6vw,16px)] ml-auto">
        {user && <NotificationsBell />}
        <ProfileDropdown />
      </div>
    </nav>
  );
}
