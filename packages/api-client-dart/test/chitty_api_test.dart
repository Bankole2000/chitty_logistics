import 'dart:convert';
import 'dart:typed_data';

import 'package:chitty_api_client/chitty_api_client.dart';
import 'package:dio/dio.dart';
import 'package:test/test.dart';

/// Answers every request with [respond] and records what was sent.
class MockAdapter implements HttpClientAdapter {
  MockAdapter(this.respond);

  final (int, Object?) Function(RequestOptions options) respond;
  final requests = <RequestOptions>[];

  @override
  Future<ResponseBody> fetch(
    RequestOptions options,
    Stream<Uint8List>? requestStream,
    Future<void>? cancelFuture,
  ) async {
    requests.add(options);
    final (status, body) = respond(options);
    return ResponseBody.fromString(
      jsonEncode(body),
      status,
      headers: {
        Headers.contentTypeHeader: [Headers.jsonContentType],
      },
    );
  }

  @override
  void close({bool force = false}) {}
}

const baseUrl = 'http://api.test';

void main() {
  group('GET /health', () {
    test('returns the typed Health model and sends x-request-id', () async {
      final adapter = MockAdapter(
        (_) => (200, {'status': 'ok', 'database': 'ok'}),
      );
      final api = ChittyApi(
        baseUrl: baseUrl,
        httpClientAdapter: adapter,
        newRequestId: () => 'req-1',
      );

      final health = await api.send((c) => c.health.health());

      expect(health, isA<Health>());
      expect(health.status, 'ok');
      expect(health.database, 'ok');
      expect(adapter.requests.single.uri.toString(), '$baseUrl/health');
      expect(adapter.requests.single.headers[requestIdHeader], 'req-1');
    });

    test('keeps an x-request-id the caller already set', () async {
      final adapter = MockAdapter(
        (_) => (200, {'status': 'ok', 'database': 'ok'}),
      );
      final api = ChittyApi(baseUrl: baseUrl, httpClientAdapter: adapter);
      api.dio.interceptors.insert(
        0,
        InterceptorsWrapper(
          onRequest: (options, handler) {
            options.headers[requestIdHeader] = 'from-caller';
            handler.next(options);
          },
        ),
      );

      await api.send((c) => c.health.health());

      expect(adapter.requests.single.headers[requestIdHeader], 'from-caller');
    });

    test('generates a UUID v4 request id by default', () async {
      final adapter = MockAdapter(
        (_) => (200, {'status': 'ok', 'database': 'ok'}),
      );
      final api = ChittyApi(baseUrl: baseUrl, httpClientAdapter: adapter);

      await api.send((c) => c.health.health());

      expect(
        adapter.requests.single.headers[requestIdHeader],
        matches(
          RegExp(
            r'^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$',
          ),
        ),
      );
    });
  });

  group('error responses', () {
    test('an ErrorBody becomes a typed ApiException', () async {
      final adapter = MockAdapter(
        (_) => (
          500,
          {
            'error': {
              'code': 'internal',
              'message': 'Something went wrong.',
              'request_id': 'req-2',
              'details': {'hint': 'retry'},
            },
          },
        ),
      );
      final api = ChittyApi(baseUrl: baseUrl, httpClientAdapter: adapter);

      await expectLater(
        api.send((c) => c.health.health()),
        throwsA(
          isA<ApiException>()
              .having((e) => e.statusCode, 'statusCode', 500)
              .having((e) => e.code, 'code', 'internal')
              .having((e) => e.message, 'message', 'Something went wrong.')
              .having((e) => e.requestId, 'requestId', 'req-2')
              .having((e) => e.details, 'details', {'hint': 'retry'}),
        ),
      );
    });

    test('a null details and request_id are allowed', () async {
      final adapter = MockAdapter(
        (_) => (
          404,
          {
            'error': {
              'code': 'not_found',
              'message': 'The requested resource was not found.',
              'request_id': null,
              'details': null,
            },
          },
        ),
      );
      final api = ChittyApi(baseUrl: baseUrl, httpClientAdapter: adapter);

      await expectLater(
        api.send((c) => c.health.health()),
        throwsA(
          isA<ApiException>()
              .having((e) => e.code, 'code', 'not_found')
              .having((e) => e.details, 'details', isNull),
        ),
      );
    });

    test('a body in another shape stays a DioException', () async {
      // /health answers 503 with a Health body, not an ErrorBody.
      final adapter = MockAdapter(
        (_) => (503, {'status': 'degraded', 'database': 'unavailable'}),
      );
      final api = ChittyApi(baseUrl: baseUrl, httpClientAdapter: adapter);

      await expectLater(
        api.send((c) => c.health.health()),
        throwsA(
          isA<DioException>().having(
            (e) => e.response?.statusCode,
            'status',
            503,
          ),
        ),
      );
    });
  });
}
