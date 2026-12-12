export interface LiveStreamHandle {
	stop: () => void;
}

export interface LiveStreamOptions {
	url: string;
	events: string[];
	onRefresh: () => void;
	pollIntervalMs?: number;
	maxConsecutiveErrors?: number;
}

/**
 * Connects to a live SSE endpoint and gracefully falls back to visibility-aware
 * polling if repeated stream drops occur (preventing reconnect storms on Workers Free).
 */
export function connectLiveStream({
	url,
	events,
	onRefresh,
	pollIntervalMs = 10_000,
	maxConsecutiveErrors = 3
}: LiveStreamOptions): LiveStreamHandle {
	let es: EventSource | null = null;
	let pollTimer: number | null = null;
	let stopped = false;
	let consecutiveErrors = 0;

	function startPollingFallback() {
		if (stopped || pollTimer !== null || typeof window === 'undefined') return;
		pollTimer = window.setInterval(() => {
			if (!stopped && typeof document !== 'undefined' && !document.hidden) {
				onRefresh();
			}
		}, pollIntervalMs);
	}

	if (typeof EventSource !== 'undefined') {
		es = new EventSource(url, { withCredentials: true });
		const handleEvent = () => {
			consecutiveErrors = 0;
			if (!stopped) onRefresh();
		};
		for (const evt of events) {
			es.addEventListener(evt, handleEvent);
		}
		es.onerror = () => {
			consecutiveErrors += 1;
			if (consecutiveErrors >= maxConsecutiveErrors) {
				es?.close();
				es = null;
				startPollingFallback();
			}
		};
	} else {
		startPollingFallback();
	}

	return {
		stop() {
			stopped = true;
			es?.close();
			es = null;
			if (pollTimer !== null && typeof window !== 'undefined') {
				window.clearInterval(pollTimer);
				pollTimer = null;
			}
		}
	};
}
