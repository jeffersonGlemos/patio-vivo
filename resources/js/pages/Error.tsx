import { usePageI18n } from '../lib/i18n';

interface Props {
    error: {
        status: number;
        message: string;
    };
}

// The server sends the standard English reason phrase, which is the key; custom messages pass through.
export default function Error({ error }: Props) {
    const { t } = usePageI18n();
    return (
        <>
            <div className="flex min-h-screen items-center justify-center bg-white px-6 text-[#1b1b18]">
                <main className="flex items-center gap-4 text-[#706f6c]">
                    <span className="border-r border-[#1b1b18]/10 pr-4 text-lg font-medium text-[#1b1b18]">
                        {error.status}
                    </span>
                    <p className="text-sm">{t(`http.${error.message}`).replace(/^http\./, '')}</p>
                </main>
            </div>
        </>
    );
}
