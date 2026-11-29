// Typed client for the Chitty Logistics api (docs/TECHNICAL.md, ADR-001).
//
// `createApiClient` returns an openapi-fetch client typed by the generated `paths`, so a
// contract change shows up as a type error in the apps. Every request carries an
// `x-request-id`; error responses in the standard body (docs/TECHNICAL.md, Error
// responses) become `ApiError`s through `toApiError` or `unwrap`.
import createClient, { type Client, type Middleware } from "openapi-fetch";
import type { components, operations, paths } from "./schema";

export type { components, operations, paths };
export type ErrorBody = components["schemas"]["ErrorBody"];
export type ErrorDetail = components["schemas"]["ErrorDetail"];
export type ApiClient = Client<paths>;

export const REQUEST_ID_HEADER = "x-request-id";

export interface ApiClientOptions {
  /** The api's URL from the app's public configuration, e.g. http://127.0.0.1:18081. */
  baseUrl: string;
  /** Makes the `x-request-id` for a request; defaults to a random UUID. */
  requestId?: () => string;
  /** The fetch to use; defaults to the global fetch (tests pass a mock). */
  fetch?: typeof globalThis.fetch;
  /** Headers sent with every request. Never put secrets in a web app's configuration. */
  headers?: Record<string, string>;
}

export function createApiClient(options: ApiClientOptions): ApiClient {
  const makeRequestId = options.requestId ?? (() => globalThis.crypto.randomUUID());
  const client = createClient<paths>({
    baseUrl: options.baseUrl,
    headers: options.headers,
    fetch: options.fetch,
  });
  client.use(requestIdMiddleware(makeRequestId));
  return client;
}

function requestIdMiddleware(makeRequestId: () => string): Middleware {
  return {
    onRequest({ request }) {
      if (!request.headers.has(REQUEST_ID_HEADER)) {
        request.headers.set(REQUEST_ID_HEADER, makeRequestId());
      }
      return request;
    },
  };
}

/** Code used when an error response does not have the standard body (e.g. a proxy's 502 page). */
export const UNEXPECTED_RESPONSE = "unexpected_response";

/** An error response from the api, with the fields of the standard error body. */
export class ApiError extends Error {
  readonly status: number;
  readonly code: string;
  readonly requestId: string | null;
  readonly details: ErrorDetail["details"];
  /** The response body as received. */
  readonly body: unknown;

  constructor(status: number, detail: ErrorDetail, body: unknown) {
    super(detail.message);
    this.name = "ApiError";
    this.status = status;
    this.code = detail.code;
    this.requestId = detail.request_id;
    this.details = detail.details;
    this.body = body;
  }
}

export function isErrorBody(value: unknown): value is ErrorBody {
  if (typeof value !== "object" || value === null || !("error" in value)) return false;
  const detail = (value as { error: unknown }).error;
  return (
    typeof detail === "object" &&
    detail !== null &&
    typeof (detail as ErrorDetail).code === "string" &&
    typeof (detail as ErrorDetail).message === "string"
  );
}

/**
 * Turns an error response into an `ApiError`. A body that is not the standard error body
 * gets the code `unexpected_response`; the request id then comes from the response header.
 */
export function toApiError(body: unknown, response: Response): ApiError {
  if (isErrorBody(body)) {
    const detail = body.error;
    return new ApiError(
      response.status,
      {
        code: detail.code,
        message: detail.message,
        request_id: detail.request_id ?? response.headers.get(REQUEST_ID_HEADER),
        details: detail.details ?? null,
      },
      body,
    );
  }
  return new ApiError(
    response.status,
    {
      code: UNEXPECTED_RESPONSE,
      message: `The api answered ${response.status} without the standard error body.`,
      request_id: response.headers.get(REQUEST_ID_HEADER),
      details: null,
    },
    body,
  );
}

/** The shape of an openapi-fetch result: data on success, error otherwise. */
type FetchResult = { data?: unknown; error?: unknown; response: Response };

/** Returns the data of a successful call, or throws the error response as an `ApiError`. */
export async function unwrap<R extends FetchResult>(
  call: Promise<R>,
): Promise<NonNullable<R["data"]>> {
  const result = await call;
  if (result.error !== undefined || !result.response.ok) {
    throw toApiError(result.error, result.response);
  }
  return result.data as NonNullable<R["data"]>;
}
