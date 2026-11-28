import 'package:dio/dio.dart';

import 'api_exception.dart';
import 'generated.dart';
import 'request_id.dart';

/// The api client for the Flutter apps: the generated [ChittyClient] on a [Dio]
/// that sends `x-request-id`, with errors mapped to [ApiException].
///
/// The base URL comes from the app's public configuration; never put secrets here.
/// Apps add their own interceptors (e.g. the staff session's bearer token) to [dio].
class ChittyApi {
  ChittyApi({
    required String baseUrl,
    HttpClientAdapter? httpClientAdapter,
    String Function()? newRequestId,
  }) : dio = Dio(BaseOptions(baseUrl: baseUrl)) {
    if (httpClientAdapter != null) dio.httpClientAdapter = httpClientAdapter;
    dio.interceptors.add(RequestIdInterceptor(newId: newRequestId));
    client = ChittyClient(dio, baseUrl: baseUrl);
  }

  final Dio dio;

  /// The generated client, with one sub-client per contract tag (`health`, `staff`, …).
  late final ChittyClient client;

  /// Runs [request] on the generated client and throws an [ApiException] when the
  /// api answers with an `ErrorBody`. Other failures (no connection, timeouts,
  /// bodies in another shape) are rethrown as the original [DioException].
  Future<T> send<T>(Future<T> Function(ChittyClient client) request) async {
    try {
      return await request(client);
    } on DioException catch (error) {
      final apiError = ApiException.fromDioException(error);
      if (apiError == null) rethrow;
      throw apiError;
    }
  }
}
