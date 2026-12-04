package r2

import (
	"bytes"
	"context"
	"errors"
	"fmt"
	"io"
	"net/http"
	"os"

	"github.com/aws/aws-sdk-go-v2/aws"
	awshttp "github.com/aws/aws-sdk-go-v2/aws/transport/http"
	"github.com/aws/aws-sdk-go-v2/credentials"
	"github.com/aws/aws-sdk-go-v2/service/s3"
	"github.com/aws/aws-sdk-go-v2/service/s3/types"
	"github.com/aws/smithy-go"

	"github.com/spectre-oss/spectreos/tools/nix-cache/internal/config"
)

type ObjectInfo struct {
	Key         string
	Size        int64
	ETag        string
	ContentType string
}

type PutOptions struct {
	ContentType  string
	CacheControl string
	IfMatch      string
}

// ObjectStore abstracts Cloudflare R2 S3 operations so the cache engine can be
// thoroughly tested offline with an in-memory store.
type ObjectStore interface {
	Head(ctx context.Context, key string) (*ObjectInfo, bool, error)
	PutBytes(ctx context.Context, key string, data []byte, opts PutOptions) (etag string, err error)
	PutFile(ctx context.Context, key string, filePath string, size int64, opts PutOptions) (etag string, err error)
	GetBytes(ctx context.Context, key string) (data []byte, etag string, found bool, err error)
	Delete(ctx context.Context, key string) error
	ListKeys(ctx context.Context, prefix string) ([]ObjectInfo, error)
}

type S3Client struct {
	client *s3.Client
	bucket string
}

// NewS3Client builds a Cloudflare R2-compatible AWS SDK v2 S3 client.
// R2 requires region "auto", path-style addressing, and checksum-when-required mode.
func NewS3Client(cfg config.R2Config) *S3Client {
	awsCfg := aws.Config{
		Region: "auto",
		Credentials: credentials.NewStaticCredentialsProvider(
			cfg.AccessKeyID,
			cfg.SecretAccessKey,
			"",
		),
		RequestChecksumCalculation: aws.RequestChecksumCalculationWhenRequired,
		ResponseChecksumValidation: aws.ResponseChecksumValidationWhenRequired,
	}

	client := s3.NewFromConfig(awsCfg, func(o *s3.Options) {
		o.BaseEndpoint = aws.String(cfg.Endpoint)
		o.UsePathStyle = true
	})

	return &S3Client{
		client: client,
		bucket: cfg.Bucket,
	}
}

func isNotFound(err error) bool {
	if err == nil {
		return false
	}
	var nf *types.NotFound
	if errors.As(err, &nf) {
		return true
	}
	var nsk *types.NoSuchKey
	if errors.As(err, &nsk) {
		return true
	}
	var respErr *awshttp.ResponseError
	if errors.As(err, &respErr) && respErr.HTTPStatusCode() == http.StatusNotFound {
		return true
	}
	var apiErr smithy.APIError
	if errors.As(err, &apiErr) {
		code := apiErr.ErrorCode()
		if code == "NotFound" || code == "NoSuchKey" || code == "404" {
			return true
		}
	}
	return false
}

func (c *S3Client) Head(ctx context.Context, key string) (*ObjectInfo, bool, error) {
	out, err := c.client.HeadObject(ctx, &s3.HeadObjectInput{
		Bucket: aws.String(c.bucket),
		Key:    aws.String(key),
	})
	if err != nil {
		if isNotFound(err) {
			return nil, false, nil
		}
		return nil, false, fmt.Errorf("r2 head %s: %w", key, err)
	}
	return &ObjectInfo{
		Key:         key,
		Size:        aws.ToInt64(out.ContentLength),
		ETag:        aws.ToString(out.ETag),
		ContentType: aws.ToString(out.ContentType),
	}, true, nil
}

func (c *S3Client) PutBytes(ctx context.Context, key string, data []byte, opts PutOptions) (string, error) {
	in := &s3.PutObjectInput{
		Bucket:        aws.String(c.bucket),
		Key:           aws.String(key),
		Body:          bytes.NewReader(data),
		ContentLength: aws.Int64(int64(len(data))),
	}
	if opts.ContentType != "" {
		in.ContentType = aws.String(opts.ContentType)
	}
	if opts.CacheControl != "" {
		in.CacheControl = aws.String(opts.CacheControl)
	}
	if opts.IfMatch != "" {
		in.IfMatch = aws.String(opts.IfMatch)
	}
	out, err := c.client.PutObject(ctx, in)
	if err != nil {
		return "", fmt.Errorf("r2 put %s: %w", key, err)
	}
	return aws.ToString(out.ETag), nil
}

func (c *S3Client) PutFile(ctx context.Context, key string, filePath string, size int64, opts PutOptions) (string, error) {
	f, err := os.Open(filePath)
	if err != nil {
		return "", fmt.Errorf("open upload file for %s: %w", key, err)
	}
	defer f.Close()

	in := &s3.PutObjectInput{
		Bucket:        aws.String(c.bucket),
		Key:           aws.String(key),
		Body:          f,
		ContentLength: aws.Int64(size),
	}
	if opts.ContentType != "" {
		in.ContentType = aws.String(opts.ContentType)
	}
	if opts.CacheControl != "" {
		in.CacheControl = aws.String(opts.CacheControl)
	}
	if opts.IfMatch != "" {
		in.IfMatch = aws.String(opts.IfMatch)
	}
	out, err := c.client.PutObject(ctx, in)
	if err != nil {
		return "", fmt.Errorf("r2 put file %s: %w", key, err)
	}
	return aws.ToString(out.ETag), nil
}

func (c *S3Client) GetBytes(ctx context.Context, key string) ([]byte, string, bool, error) {
	out, err := c.client.GetObject(ctx, &s3.GetObjectInput{
		Bucket: aws.String(c.bucket),
		Key:    aws.String(key),
	})
	if err != nil {
		if isNotFound(err) {
			return nil, "", false, nil
		}
		return nil, "", false, fmt.Errorf("r2 get %s: %w", key, err)
	}
	defer out.Body.Close()
	data, err := io.ReadAll(out.Body)
	if err != nil {
		return nil, "", false, fmt.Errorf("r2 read %s: %w", key, err)
	}
	return data, aws.ToString(out.ETag), true, nil
}

func (c *S3Client) Delete(ctx context.Context, key string) error {
	_, err := c.client.DeleteObject(ctx, &s3.DeleteObjectInput{
		Bucket: aws.String(c.bucket),
		Key:    aws.String(key),
	})
	if err != nil && !isNotFound(err) {
		return fmt.Errorf("r2 delete %s: %w", key, err)
	}
	return nil
}

func (c *S3Client) ListKeys(ctx context.Context, prefix string) ([]ObjectInfo, error) {
	in := &s3.ListObjectsV2Input{
		Bucket: aws.String(c.bucket),
	}
	if prefix != "" {
		in.Prefix = aws.String(prefix)
	}
	pager := s3.NewListObjectsV2Paginator(c.client, in)
	var out []ObjectInfo
	for pager.HasMorePages() {
		page, err := pager.NextPage(ctx)
		if err != nil {
			return nil, fmt.Errorf("r2 list prefix=%q: %w", prefix, err)
		}
		for _, obj := range page.Contents {
			out = append(out, ObjectInfo{
				Key:  aws.ToString(obj.Key),
				Size: aws.ToInt64(obj.Size),
				ETag: aws.ToString(obj.ETag),
			})
		}
	}
	return out, nil
}
