import { useI18n } from '../../lib/i18n';

/** The product's name from the catalog, its last word in the accent color. */
export function Brand({ className = '' }: { className?: string }) {
    const { t } = useI18n();
    const name = t('app.name');
    const split = name.lastIndexOf(' ');

    return (
        <span className={`font-bold tracking-tight whitespace-nowrap text-slate-900 ${className}`}>
            {split < 0 ? (
                name
            ) : (
                <>
                    {name.slice(0, split)} <span className="text-blue-600">{name.slice(split + 1)}</span>
                </>
            )}
        </span>
    );
}
