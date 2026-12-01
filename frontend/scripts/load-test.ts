/**
 * TechMart load test — throughput, error rate and latency percentiles.
 *
 * Zero dependencies: Deno's own `fetch` plus a closed-loop worker pool, so the
 * numbers describe the API and not a benchmarking library.
 *
 *   deno task load --target http://localhost:8080 --path /api/health
 *   deno task load --concurrency 64 --duration 30 --path /api/products?per_page=20
 *
 * Every response is checked (status, JSON content type, parseable body), so a
 * 200 that returns HTML counts as a failure instead of silently inflating the
 * throughput number. Exit code is 1 when any request failed, which makes the
 * script usable as a smoke test in CI.
 */

interface Options {
	target: string;
	paths: string[];
	durationMs: number;
	warmupMs: number;
	concurrency: number;
	timeoutMs: number;
	json: boolean;
}

interface Sample {
	/** Wall-clock duration of one request, in milliseconds. */
	ms: number;
	/** HTTP status, or 0 when the request never produced a response. */
	status: number;
	/** Why the response was rejected (transport failure, bad body, …). */
	failure: string | null;
}

interface Report {
	target: string;
	paths: string[];
	concurrency: number;
	duration_s: number;
	requests: number;
	rps: number;
	success: number;
	errors: number;
	error_rate_pct: number;
	latency_ms: {
		min: number;
		mean: number;
		p50: number;
		p75: number;
		p90: number;
		p95: number;
		p99: number;
		max: number;
	};
	status_codes: Record<string, number>;
	failures: Record<string, number>;
}

const USAGE = `TechMart load test

  deno task load [options]

Options
  --target <url>        API base URL            (default http://localhost:8080)
  --path <path>         Request path, repeatable or comma separated
                                                (default /api/health)
  --duration <seconds>  Measured phase length    (default 10)
  --warmup <seconds>    Untimed warm-up phase    (default 2)
  --concurrency <n>     Virtual users            (default 16)
  --timeout <seconds>   Per-request timeout      (default 10)
  --json                Print one JSON object instead of a report
  --help                Show this text

Example
  deno task load --concurrency 64 --duration 30 \\
    --path /api/health,/api/products?per_page=20,/api/dashboard
`;

class UsageError extends Error {}

function number(value: string | undefined, flag: string, fallback: number, min: number): number {
	const parsed = value === undefined ? fallback : Number(value);
	if (!Number.isFinite(parsed) || parsed < min) {
		throw new UsageError(`${flag} expects a number >= ${min}, got "${value ?? ''}"`);
	}
	return parsed;
}

function parseArgs(argv: string[]): Options {
	const options: Options = {
		target: 'http://localhost:8080',
		paths: [],
		durationMs: 10_000,
		warmupMs: 2_000,
		concurrency: 16,
		timeoutMs: 10_000,
		json: false
	};

	for (let index = 0; index < argv.length; index += 1) {
		const raw = argv[index] ?? '';
		const [flag = '', inline] = raw.split(/=(.*)/s, 2) as [string, string | undefined];
		const take = (): string | undefined => inline ?? argv[++index];

		switch (flag) {
			case '--target': {
				const value = take();
				if (!value) throw new UsageError('--target expects a URL');
				options.target = value.replace(/\/+$/, '');
				break;
			}
			case '--path': {
				const value = take();
				if (!value) throw new UsageError('--path expects a request path');
				options.paths.push(
					...value
						.split(',')
						.map((path) => path.trim())
						.filter(Boolean)
						.map((path) => (path.startsWith('/') ? path : `/${path}`))
				);
				break;
			}
			case '--duration':
				options.durationMs = number(take(), '--duration', 10, 0.1) * 1000;
				break;
			case '--warmup':
				options.warmupMs = number(take(), '--warmup', 2, 0) * 1000;
				break;
			case '--concurrency':
				options.concurrency = Math.trunc(number(take(), '--concurrency', 16, 1));
				break;
			case '--timeout':
				options.timeoutMs = number(take(), '--timeout', 10, 0.1) * 1000;
				break;
			case '--json':
				options.json = true;
				break;
			case '--help':
			case '-h':
				console.log(USAGE);
				Deno.exit(0);
				break;
			default:
				throw new UsageError(`Unknown option "${flag}"\n\n${USAGE}`);
		}
	}

	if (options.paths.length === 0) options.paths.push('/api/health');
	return options;
}

/**
 * One virtual user: request → wait → request, until the deadline. Latencies are
 * kept in a local array so workers never contend on shared state.
 */
async function hammer(options: Options, deadline: number): Promise<Sample[]> {
	const samples: Sample[] = [];
	let cursor = 0;

	while (Date.now() < deadline) {
		const path = options.paths[cursor % options.paths.length] ?? '/api/health';
		cursor += 1;
		const started = performance.now();
		let status = 0;
		let failure: string | null = null;

		try {
			const response = await fetch(`${options.target}${path}`, {
				headers: { accept: 'application/json' },
				signal: AbortSignal.timeout(options.timeoutMs)
			});
			status = response.status;
			const body = await response.text();

			if (status < 200 || status >= 300) {
				failure = `HTTP ${status}`;
			} else if (!response.headers.get('content-type')?.includes('application/json')) {
				failure = 'non-JSON content type';
			} else {
				try {
					JSON.parse(body);
				} catch {
					failure = 'invalid JSON body';
				}
			}
		} catch (cause) {
			failure = cause instanceof Error ? cause.message : String(cause);
		}

		samples.push({ ms: performance.now() - started, status, failure });
	}

	return samples;
}

/** Nearest-rank percentile over an ascending array (0-based input). */
function percentile(sorted: number[], fraction: number): number {
	if (sorted.length === 0) return 0;
	const rank = Math.ceil(fraction * sorted.length) - 1;
	const index = Math.min(sorted.length - 1, Math.max(0, rank));
	return sorted[index] ?? 0;
}

function round(value: number): number {
	return Math.round(value * 100) / 100;
}

function summarize(options: Options, samples: Sample[], elapsedMs: number): Report {
	const latencies = samples.map((sample) => sample.ms).sort((a, b) => a - b);
	const statusCodes: Record<string, number> = {};
	const failures: Record<string, number> = {};
	let success = 0;

	for (const sample of samples) {
		statusCodes[String(sample.status)] = (statusCodes[String(sample.status)] ?? 0) + 1;
		if (sample.failure === null) {
			success += 1;
		} else {
			failures[sample.failure] = (failures[sample.failure] ?? 0) + 1;
		}
	}

	const total = samples.length;
	const seconds = elapsedMs / 1000;
	const sum = latencies.reduce((acc, value) => acc + value, 0);

	return {
		target: options.target,
		paths: options.paths,
		concurrency: options.concurrency,
		duration_s: round(seconds),
		requests: total,
		rps: round(seconds > 0 ? total / seconds : 0),
		success,
		errors: total - success,
		error_rate_pct: round(total === 0 ? 0 : ((total - success) / total) * 100),
		latency_ms: {
			min: round(latencies[0] ?? 0),
			mean: round(total === 0 ? 0 : sum / total),
			p50: round(percentile(latencies, 0.5)),
			p75: round(percentile(latencies, 0.75)),
			p90: round(percentile(latencies, 0.9)),
			p95: round(percentile(latencies, 0.95)),
			p99: round(percentile(latencies, 0.99)),
			max: round(latencies[latencies.length - 1] ?? 0)
		},
		status_codes: statusCodes,
		failures
	};
}

function format(report: Report): string {
	const count = new Intl.NumberFormat('en-US');
	const latency = report.latency_ms;
	return [
		'TechMart load test',
		`  target       ${report.target}`,
		`  paths        ${report.paths.join(', ')}`,
		`  concurrency  ${report.concurrency} · duration ${report.duration_s}s`,
		'',
		`  requests     ${count.format(report.requests)}`,
		`  throughput   ${count.format(report.rps)} req/s`,
		`  success      ${count.format(report.success)} (${round(100 - report.error_rate_pct)}%)`,
		`  errors       ${count.format(report.errors)} (${report.error_rate_pct}%)`,
		'',
		`  latency ms   min ${latency.min} · mean ${latency.mean} · p50 ${latency.p50} · p75 ${latency.p75}`,
		`               p90 ${latency.p90} · p95 ${latency.p95} · p99 ${latency.p99} · max ${latency.max}`,
		'',
		`  statuses     ${Object.entries(report.status_codes)
			.sort(([a], [b]) => a.localeCompare(b))
			.map(([code, hits]) => `${code}: ${count.format(hits)}`)
			.join(' · ')}`,
		...(Object.keys(report.failures).length > 0
			? [
					'',
					`  failures     ${Object.entries(report.failures)
						.sort(([, a], [, b]) => b - a)
						.map(([reason, hits]) => `${reason} × ${count.format(hits)}`)
						.join(' · ')}`
				]
			: [])
	].join('\n');
}

async function main(): Promise<void> {
	const options = parseArgs(Deno.args);

	if (options.warmupMs > 0) {
		process.stdout.write(`warming up for ${options.warmupMs / 1000}s… `);
		await Promise.all(
			Array.from({ length: options.concurrency }, () =>
				hammer(options, Date.now() + options.warmupMs)
			)
		);
		console.log('done');
	}

	const started = Date.now();
	const deadline = started + options.durationMs;
	const workerSamples = await Promise.all(
		Array.from({ length: options.concurrency }, () => hammer(options, deadline))
	);
	const elapsed = Date.now() - started;

	const report = summarize(options, workerSamples.flat(), elapsed);
	console.log(options.json ? JSON.stringify(report, null, 2) : format(report));

	if (report.errors > 0) Deno.exitCode = 1;
}

try {
	await main();
} catch (error) {
	if (error instanceof UsageError) {
		console.error(error.message);
		Deno.exitCode = 2;
	} else {
		console.error(error instanceof Error ? error.stack : String(error));
		Deno.exitCode = 1;
	}
}
