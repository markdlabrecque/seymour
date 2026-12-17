import { Form, usePage } from '@inertiajs/react';

interface LoginForm {
    email: string;
    password: string;
}

const input =
    'mt-1 block w-full rounded-md border border-zinc-300 bg-white px-3 py-2 text-base shadow-xs focus:border-zinc-900 focus:outline-2 focus:outline-zinc-900/20 aria-invalid:border-red-600';

export default function Login() {
    const { name } = usePage().props;

    return (
        <div className="flex min-h-screen items-center justify-center bg-zinc-50 px-4 text-zinc-900">
            <main className="w-full max-w-sm min-w-0">
                <h1 className="text-center text-2xl font-semibold tracking-tight break-words">Sign in to {name}</h1>
                <Form<LoginForm>
                    action="/login"
                    method="post"
                    resetOnError={['password']}
                    className="mt-8 space-y-5 rounded-lg border border-zinc-200 bg-white p-6 shadow-sm"
                >
                    {({ errors, processing }) => (
                        <>
                            <div>
                                <label htmlFor="email" className="block text-sm font-medium">
                                    Email address
                                </label>
                                <input
                                    id="email"
                                    name="email"
                                    type="email"
                                    autoComplete="username"
                                    required
                                    aria-invalid={errors.email ? true : undefined}
                                    aria-describedby={errors.email ? 'email-error' : undefined}
                                    className={input}
                                />
                                {errors.email && (
                                    <p id="email-error" className="mt-1 text-sm text-red-700">
                                        {errors.email}
                                    </p>
                                )}
                            </div>
                            <div>
                                <label htmlFor="password" className="block text-sm font-medium">
                                    Password
                                </label>
                                <input
                                    id="password"
                                    name="password"
                                    type="password"
                                    autoComplete="current-password"
                                    required
                                    aria-invalid={errors.password ? true : undefined}
                                    aria-describedby={errors.password ? 'password-error' : undefined}
                                    className={input}
                                />
                                {errors.password && (
                                    <p id="password-error" className="mt-1 text-sm text-red-700">
                                        {errors.password}
                                    </p>
                                )}
                            </div>
                            <label htmlFor="remember" className="flex items-center gap-2 text-sm">
                                <input
                                    id="remember"
                                    name="remember"
                                    type="checkbox"
                                    value="1"
                                    className="size-4 accent-zinc-900"
                                />
                                Keep me signed in
                            </label>
                            <button
                                type="submit"
                                disabled={processing}
                                className="w-full rounded-md bg-zinc-900 px-4 py-2 font-medium text-white hover:bg-zinc-700 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-zinc-900 disabled:opacity-60"
                            >
                                {processing ? 'Signing in…' : 'Sign in'}
                            </button>
                        </>
                    )}
                </Form>
            </main>
        </div>
    );
}
