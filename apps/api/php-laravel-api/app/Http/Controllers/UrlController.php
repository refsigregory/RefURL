<?php

namespace App\Http\Controllers;

use App\Http\Requests\StoreUrlRequest;
use App\Http\Requests\UpdateUrlRequest;
use App\Http\Resources\UrlResource;
use App\Models\Url;
use App\Services\UrlService;
use App\Support\Envelope;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;
use Illuminate\Http\Response;
use Illuminate\Support\Facades\Auth;

class UrlController
{
    public function __construct(private readonly UrlService $urls) {}

    /** Public: a valid token attributes the link to its user; otherwise it is anonymous. */
    public function shorten(StoreUrlRequest $request): JsonResponse
    {
        $owner = Auth::guard('api')->id();

        return $this->created($this->urls->create($owner === null ? null : (int) $owner, $request->validated()));
    }

    public function store(StoreUrlRequest $request): JsonResponse
    {
        return $this->created($this->urls->create($this->caller($request), $request->validated()));
    }

    public function index(Request $request): JsonResponse
    {
        $urls = $this->urls->listFor($this->caller($request));

        return Envelope::success(UrlResource::collection($urls)->resolve());
    }

    public function show(Request $request, string $id): JsonResponse
    {
        return Envelope::success((new UrlResource($this->urls->findFor($this->caller($request), $id)))->resolve());
    }

    public function update(UpdateUrlRequest $request, string $id): JsonResponse
    {
        $url = $this->urls->update($this->caller($request), $id, $request->changes());

        return Envelope::success((new UrlResource($url))->resolve(), 'URL updated successfully');
    }

    public function destroy(Request $request, string $id): JsonResponse
    {
        $this->urls->delete($this->caller($request), $id);

        return Envelope::success(message: 'URL deleted successfully');
    }

    public function follow(string $shortCode): Response
    {
        // 302, not 301: a permanent redirect is cached, after which clicks stop
        // counting and an edited link no longer takes effect. no-referrer keeps
        // the short code from the destination.
        return new Response('', 302, [
            'Location' => $this->urls->follow($shortCode),
            'Cache-Control' => 'no-store',
            'Referrer-Policy' => 'no-referrer',
        ]);
    }

    private function created(Url $url): JsonResponse
    {
        return Envelope::success((new UrlResource($url))->resolve(), 'URL created successfully', 201);
    }

    /** The signed-in user; these routes sit behind auth:api, so there always is one. */
    private function caller(Request $request): int
    {
        return (int) $request->user()?->getAuthIdentifier();
    }
}
